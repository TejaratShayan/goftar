//! One spelling of each letter, spoken numbers, and the comparison of two texts.

pub mod markup;
pub mod phonemes;
pub mod sentences;
pub mod spelling;

use crate::{HeardWord, Language};
use regex::Regex;
use std::sync::LazyLock;

/// Vowel marks and other signs on Arabic letters.
pub fn is_mark(c: char) -> bool {
    matches!(c, '\u{0610}'..='\u{061a}' | '\u{064b}'..='\u{065f}' | '\u{0670}')
}
pub fn is_letter(c: char) -> bool {
    c.is_alphabetic() && !is_mark(c)
}

/// One code point for each letter, ASCII digits, tidy spaces. Line breaks stay.
pub fn normalize(text: &str) -> String {
    static LONG: LazyLock<Regex> = LazyLock::new(|| Regex::new("([اآوی])ـ{2,}").unwrap());
    static GAPS: LazyLock<Regex> = LazyLock::new(|| Regex::new("[ \t]+").unwrap());
    static JOINERS: LazyLock<Regex> = LazyLock::new(|| Regex::new("\u{200c}{2,}").unwrap());
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    let text: String = LONG
        .replace_all(&text, "$1$1$1")
        .chars()
        .filter_map(|c| match c {
            'ي' | 'ى' => Some('ی'),
            'ك' => Some('ک'),
            'ة' | 'ە' | 'ہ' | 'ھ' => Some('ه'),
            'ـ' | '\u{200e}' | '\u{200f}' | '\u{feff}' => None,
            '\u{a0}' => Some(' '),
            '۰'..='۹' => char::from_digit(c as u32 - '۰' as u32, 10),
            '٠'..='٩' => char::from_digit(c as u32 - '٠' as u32, 10),
            _ => Some(c),
        })
        .collect();
    let text = JOINERS.replace_all(&text, "\u{200c}");
    GAPS.replace_all(&text, " ").into_owned()
}

/// 0 to 999,999,999,999 in Persian words.
pub fn cardinal(mut n: u64) -> String {
    const ONES: [&str; 20] = [
        "صفر",
        "یک",
        "دو",
        "سه",
        "چهار",
        "پنج",
        "شش",
        "هفت",
        "هشت",
        "نه",
        "ده",
        "یازده",
        "دوازده",
        "سیزده",
        "چهارده",
        "پانزده",
        "شانزده",
        "هفده",
        "هجده",
        "نوزده",
    ];
    const TENS: [&str; 10] = ["", "", "بیست", "سی", "چهل", "پنجاه", "شصت", "هفتاد", "هشتاد", "نود"];
    const HUNDREDS: [&str; 10] = ["", "صد", "دویست", "سیصد", "چهارصد", "پانصد", "ششصد", "هفتصد", "هشتصد", "نهصد"];
    if n < 20 {
        return ONES[n as usize].into();
    }
    let mut parts: Vec<String> = Vec::new();
    for (size, name) in [(1_000_000_000, "میلیارد"), (1_000_000, "میلیون"), (1_000, "هزار")] {
        let count = n / size;
        if count > 0 {
            parts.push(if count == 1 && size == 1_000 { name.into() } else { format!("{} {name}", cardinal(count)) });
        }
        n %= size;
    }
    if n >= 100 {
        parts.push(HUNDREDS[(n / 100) as usize].into());
    }
    n %= 100;
    if n >= 20 {
        parts.push(TENS[(n / 10) as usize].into());
        n %= 10;
    }
    if n > 0 {
        parts.push(ONES[n as usize].into());
    }
    parts.join(" و ")
}

/// Numbers as Persian words. Other languages are left alone: their models have rules of their own.
pub fn spoken_numbers(text: &str, language: Language) -> String {
    static NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]{1,3}(?:[,٬][0-9]{3})+|[0-9]{1,12}").unwrap());
    if language != Language::Fa {
        return text.into();
    }
    NUMBER
        .replace_all(text, |found: &regex::Captures| {
            let digits: String = found[0].chars().filter(char::is_ascii_digit).collect();
            digits
                .parse()
                .map_or_else(|_| found[0].to_string(), |n: u64| if n < 1_000_000_000_000 { cardinal(n) } else { digits })
        })
        .into_owned()
}

/// Only the letters, without vowel marks, spaces and punctuation: what a recogniser can be expected to agree on.
pub fn letters(text: &str, language: Language) -> Vec<char> {
    let spoken = spoken_numbers(&normalize(text), language);
    let plain: String = spoken.chars().filter(|&c| !is_mark(c)).map(|c| if c == 'أ' || c == 'إ' { 'ا' } else { c }).collect();
    let once = spelling::collapse_drawn(&plain, |_| true);
    once.chars().filter(|&c| is_letter(c)).flat_map(char::to_lowercase).collect()
}

/// 1 for the same letters, 0 for nothing in common (normalised edit distance).
pub fn similarity(a: &str, b: &str, language: Language) -> f64 {
    let (x, y) = (letters(a, language), letters(b, language));
    if x.is_empty() || y.is_empty() {
        return f64::from(u8::from(x == y));
    }
    let mut row: Vec<usize> = (0..=y.len()).collect();
    for (i, a) in x.iter().enumerate() {
        let mut next = vec![i + 1];
        for (j, b) in y.iter().enumerate() {
            next.push((row[j + 1] + 1).min(next[j] + 1).min(row[j] + usize::from(a != b)));
        }
        row = next;
    }
    1.0 - row[y.len()] as f64 / x.len().max(y.len()) as f64
}

/// For every letter of `a` the letter of `b` that stands for it, along the cheapest way from one text to the other.
fn matching(a: &[char], b: &[char]) -> Vec<usize> {
    let width = b.len() + 1;
    let mut cost = vec![0u32; (a.len() + 1) * width];
    let differ = |i: usize, j: usize| u32::from(a[i - 1] != b[j - 1]);
    for i in 0..=a.len() {
        for j in 0..width {
            cost[i * width + j] = if i == 0 || j == 0 {
                (i + j) as u32
            } else {
                (cost[(i - 1) * width + j] + 1).min(cost[i * width + j - 1] + 1).min(cost[(i - 1) * width + j - 1] + differ(i, j))
            };
        }
    }
    let mut partner = vec![0; a.len()];
    let (mut i, mut j) = (a.len(), b.len());
    while i > 0 {
        let here = cost[i * width + j];
        if j > 0 && here == cost[(i - 1) * width + j - 1] + differ(i, j) {
            i -= 1;
            j -= 1;
            partner[i] = j;
        } else if j > 0 && here == cost[i * width + j - 1] + 1 {
            j -= 1;
        } else {
            i -= 1;
            partner[i] = j.saturating_sub(1);
        }
    }
    partner
}

/// Where each word of a sentence is heard, without the silence after it. The recogniser may have written it a little differently.
pub fn word_places(words: &[String], heard: &[HeardWord], length: f64, language: Language) -> Option<Vec<(f64, f64)>> {
    let read: Vec<(usize, char)> =
        heard.iter().enumerate().flat_map(|(i, word)| letters(&word.text, language).into_iter().map(move |c| (i, c))).collect();
    if read.is_empty() {
        return None;
    }
    let spelt: Vec<Vec<char>> = words.iter().map(|word| letters(word, language)).collect();
    let partner = matching(&spelt.concat(), &read.iter().map(|&(_, c)| c).collect::<Vec<_>>());
    if partner.is_empty() {
        return None;
    }
    let word_at = |at: usize| &heard[read[partner[at.min(partner.len() - 1)]].0];
    let mut first = 0;
    Some(
        spelt
            .iter()
            .map(|word| {
                let place = (word_at(first).start.min(length), word_at(first + word.len().saturating_sub(1)).end.min(length));
                first += word.len();
                place
            })
            .collect(),
    )
}
