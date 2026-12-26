//! Cuts a text where a stream may stop for a moment.

use super::markup::WORD;

/// Words; a shorter sentence is said together with the next one, because the model reads a single word less well.
const FEWEST: usize = 3;
const CLOSERS: [char; 7] = ['»', '”', '"', '\'', '’', ')', ']'];

fn is_end(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '؟' | '…')
}

/// The tag at the start of a text.
fn tag(text: &str) -> Option<&str> {
    let first = text.strip_prefix('<')?.chars().next()?;
    (first == '/' || first.is_ascii_lowercase()).then_some(())?;
    text.find('>').map(|end| &text[..=end])
}
/// What a tag does to the number of tags that are open around a word.
fn opens(tag: &str) -> i32 {
    let name = tag.trim_start_matches(['<', '/']);
    if tag.ends_with("/>") || !["prosody", "emphasis", "phoneme"].iter().any(|known| name.starts_with(known)) {
        0
    } else if tag.starts_with("</") {
        -1
    } else {
        1
    }
}

/// Length of the spaces and breaks at the start of a text: they belong to neither of the sentences around them.
fn gap(text: &str, markup: bool) -> usize {
    let mut rest = text.trim_start();
    while let Some(found) = tag(rest).filter(|tag| markup && tag.starts_with("<break")) {
        rest = rest[found.len()..].trim_start();
    }
    text.len() - rest.len()
}

/// The sentences of a text with their tags. A tag that goes around several sentences keeps them together.
pub fn sentences(text: &str, markup: bool) -> Vec<&str> {
    let mut parts: Vec<(usize, usize)> = Vec::new();
    let (mut from, mut at, mut open, mut words) = (0, 0, 0, 0);
    let mut plain = 0; // where the text since the last tag starts
    let mut ended = false; // whether nothing was said since the last mark
    while let Some(c) = text[at..].chars().next() {
        if let Some(found) = tag(&text[at..]).filter(|_| markup) {
            words += WORD.find_iter(&text[plain..at]).count();
            open += opens(found);
            at += found.len();
            plain = at;
        } else {
            at += c.len_utf8();
            if is_end(c) || c == '\n' {
                at += text[at..].len() - text[at..].trim_start_matches(|c| is_end(c) || CLOSERS.contains(&c)).len();
                // «3.5» goes on behind its point.
                ended = c != '.' || !text[at..].starts_with(|c: char| c.is_alphanumeric());
            } else if !c.is_whitespace() {
                ended = false;
            }
        }
        if !ended || open > 0 {
            continue;
        }
        words += WORD.find_iter(&text[plain..at]).count();
        plain = at;
        if words >= FEWEST {
            parts.push((from, at));
            at += gap(&text[at..], markup);
            (from, plain, words, ended) = (at, at, 0, false);
        }
    }
    words += WORD.find_iter(&text[plain..]).count();
    match parts.last_mut() {
        Some(_) if words == 0 => {}
        Some(last) if words < FEWEST => last.1 = text.len(),
        _ => parts.push((from, text.len())),
    }
    parts.into_iter().map(|(from, to)| &text[from..to]).collect()
}
