//! Control inside of a text: a small part of SSML, the usual markup for speech.
//!
//! ```text
//! صبر کن<break time="800ms"/> <emphasis>خیلی</emphasis> <prosody rate="80%" pitch="-2st">آروم</prosody> بیا.
//! <phoneme ph="kæduje">کدوی</phoneme> قلقله‌زن
//! ```

use regex::Regex;
use std::sync::LazyLock;

/// Seconds of silence after a word, which is counted from 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Break {
    pub after: usize,
    pub seconds: f64,
}
/// What is wanted of the words `from..to`.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    pub from: usize,
    pub to: usize,
    pub wish: Wish,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Wish {
    /// Times as long.
    Longer(f64),
    Semitones(f64),
    Decibels(f64),
    /// Sounds in IPA, for the one word.
    Sounds(String),
}
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Marked {
    pub text: String,
    pub breaks: Vec<Break>,
    pub spans: Vec<Span>,
}

/// A word: letters, their marks and digits; also sounds between slashes and an apostrophe inside.
pub(crate) static WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new("[\\p{L}\\p{M}\\p{N}\u{200c}/]+(?:['’]\\p{L}+)*").unwrap());

fn number(text: &str, unit: &str) -> Option<f64> {
    text.trim().strip_suffix(unit)?.trim().parse().ok().filter(|n: &f64| n.is_finite())
}

fn duration(text: &str) -> Option<f64> {
    number(text, "ms").map(|ms| ms / 1000.0).or_else(|| number(text, "s")).filter(|s| (0.0..=30.0).contains(s))
}

fn rate(text: &str) -> Option<f64> {
    let speed = match text {
        "x-slow" => 0.6,
        "slow" => 0.8,
        "medium" | "default" => 1.0,
        "fast" => 1.2,
        "x-fast" => 1.5,
        _ => number(text, "%").map(|p| p / 100.0).or_else(|| text.trim().parse().ok())?,
    };
    (0.35..=3.0).contains(&speed).then(|| 1.0 / speed)
}

fn pitch(text: &str) -> Option<f64> {
    let tones = match text {
        "x-low" => -4.0,
        "low" => -2.0,
        "medium" | "default" => 0.0,
        "high" => 2.0,
        "x-high" => 4.0,
        _ => number(text, "st").or_else(|| number(text, "%").filter(|p| *p > -100.0).map(|p| 12.0 * (1.0 + p / 100.0).log2()))?,
    };
    (-12.0..=12.0).contains(&tones).then_some(tones)
}

fn volume(text: &str) -> Option<f64> {
    let level = match text {
        "x-soft" => -12.0,
        "soft" => -6.0,
        "medium" | "default" => 0.0,
        "loud" => 4.0,
        "x-loud" => 7.0,
        _ => number(text, "dB")?,
    };
    (-60.0..=12.0).contains(&level).then_some(level)
}

fn wishes(tag: &str, value: impl Fn(&str) -> Option<String>) -> Result<Vec<Wish>, String> {
    let mut found = Vec::new();
    let mut add = |name: &str, read: fn(&str) -> Option<f64>, wish: fn(f64) -> Wish| match value(name) {
        Some(text) => {
            read(&text).map(|n| found.push(wish(n))).ok_or_else(|| format!("<{tag} {name}=\"{text}\"> is not understood"))
        }
        None => Ok(()),
    };
    match tag {
        "prosody" => {
            add("rate", rate, Wish::Longer)?;
            add("pitch", pitch, Wish::Semitones)?;
            add("volume", volume, Wish::Decibels)?;
        }
        "emphasis" => {
            let level = value("level").unwrap_or_else(|| "moderate".into());
            let (longer, louder) = match level.as_str() {
                "strong" => (1.35, 4.0),
                "moderate" => (1.2, 2.5),
                "none" => return Ok(found),
                "reduced" => (0.9, -3.0),
                _ => return Err(format!("<emphasis level=\"{level}\"> is not understood")),
            };
            found.extend([Wish::Longer(longer), Wish::Decibels(louder)]);
        }
        "phoneme" => found.push(Wish::Sounds(value("ph").ok_or("<phoneme> needs ph=\"…\"")?)),
        _ => {}
    }
    Ok(found)
}

/// Reads the tags; `write` prepares what stands between them. A text without any comes back as it is; `&lt;` and `&amp;` stand for the characters themselves.
pub fn parse(source: &str, write: impl Fn(&str) -> String) -> Result<Marked, String> {
    static TAG: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"<(/?)([a-z]+)((?:\s+[a-z:]+\s*=\s*(?:"[^"]*"|'[^']*'))*)\s*(/?)>"#).unwrap());
    static VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"([a-z:]+)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).unwrap());
    let plain = |text: &str| {
        text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'").replace("&amp;", "&")
    };
    let mut marked = Marked::default();
    let mut open: Vec<(String, usize, Vec<Wish>)> = Vec::new();
    let mut done = 0;
    for tag in TAG.captures_iter(source) {
        let whole = tag.get(0).unwrap();
        marked.text.push_str(&write(&plain(&source[done..whole.start()])));
        done = whole.end();
        let words = WORD.find_iter(&marked.text).count();
        let name = &tag[2];
        let value = |wanted: &str| {
            VALUE
                .captures_iter(&tag[3])
                .find(|v| &v[1] == wanted)
                .map(|v| plain(v.get(2).or_else(|| v.get(3)).map_or("", |m| m.as_str())))
        };
        match (name, &tag[1] == "/", &tag[4] == "/") {
            ("break", false, _) => {
                let seconds = match (value("time"), value("strength").as_deref()) {
                    (Some(time), _) => duration(&time)
                        .ok_or_else(|| format!("<break time=\"{time}\"> is not understood; write 500ms or 0.5s"))?,
                    (None, Some("none")) => 0.0,
                    (None, Some("x-weak" | "weak")) => 0.2,
                    (None, None | Some("medium")) => 0.5,
                    (None, Some("strong")) => 0.8,
                    (None, Some("x-strong")) => 1.2,
                    (None, Some(other)) => return Err(format!("<break strength=\"{other}\"> is not understood")),
                };
                if words > 0 {
                    marked.breaks.push(Break { after: words - 1, seconds });
                }
            }
            ("break", true, _) => {}
            ("speak" | "p" | "s", _, _) => marked.text.push(' '),
            ("prosody" | "emphasis" | "phoneme", false, false) => open.push((name.into(), words, wishes(name, value)?)),
            ("prosody" | "emphasis" | "phoneme", true, _) => {
                let (opened, from, wishes) = open.pop().ok_or_else(|| format!("</{name}> closes nothing"))?;
                if opened != name {
                    return Err(format!("</{name}> comes before </{opened}>"));
                }
                if name == "phoneme" && words != from + 1 {
                    return Err("<phoneme> goes around one word".into());
                }
                marked.spans.extend(wishes.into_iter().filter(|_| words > from).map(|wish| Span { from, to: words, wish }));
            }
            _ => return Err(format!("<{name}> is not supported")),
        }
    }
    if let Some((name, ..)) = open.pop() {
        return Err(format!("<{name}> is not closed"));
    }
    marked.text.push_str(&write(&plain(&source[done..])));
    marked.text = marked.text.trim().into();
    Ok(marked)
}
