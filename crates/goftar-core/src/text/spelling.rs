//! How words are written: drawn out, respelled, and with the commas that writers leave out.

use super::is_letter;
use crate::{prosody::words, Language};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::sync::LazyLock;

/// Runs of three or more of one letter, as (start, length) in characters.
fn runs(chars: &[char]) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let mut from = 0;
    for i in 1..=chars.len() {
        if i < chars.len() && chars[i] == chars[from] {
            continue;
        }
        if i - from >= 3 && is_letter(chars[from]) {
            found.push((from, i - from));
        }
        from = i;
    }
    found
}

/// «سلاااام» as «سلام», for the letters that `counts` accepts.
pub(crate) fn collapse_drawn(text: &str, counts: impl Fn(char) -> bool) -> String {
    static AH: LazyLock<Regex> = LazyLock::new(|| Regex::new("آا{2,}").unwrap());
    let chars: Vec<char> = AH.replace_all(text, "آ").chars().collect();
    let mut skipped = vec![false; chars.len()];
    for (from, length) in runs(&chars) {
        if counts(chars[from]) {
            skipped[from + 1..from + length].fill(true);
        }
    }
    chars.iter().zip(skipped).filter(|(_, skip)| !skip).map(|(c, _)| c).collect()
}

/// Laughter («هههه», "haha") is not a letter that is drawn out.
const LAUGHS: fn(char) -> bool = |c| c == 'ه' || c == 'h';

/// The word as it is usually written. A model and a recogniser know only that.
pub fn undrawn(text: &str) -> String {
    collapse_drawn(text, |c| !LAUGHS(c) && !c.is_ascii_digit())
}

/// How many letters the writer spent on drawing a word out; 0 when none.
pub fn drawn_letters(word: &str) -> usize {
    static AH: LazyLock<Regex> = LazyLock::new(|| Regex::new("آ(اا)").unwrap());
    let chars: Vec<char> = AH.replace_all(word, "ا$1").chars().collect();
    runs(&chars).into_iter().filter(|&(from, _)| !LAUGHS(chars[from])).map(|(_, length)| length).max().unwrap_or(0)
}

const LONG: usize = 8; // words that are said in one breath
const NEAR: usize = 3; // words that have to be on both sides of a rest

/// The word before which a long clause takes a breath, if there is a good one: nearest to the middle, and never inside of a phrase.
fn breath_in(clause: &[&str], language: Language) -> Option<usize> {
    if clause.len() <= LONG {
        return None;
    }
    let verb = |word: &&str| words::is_verb(word);
    let good = (NEAR..=clause.len() - NEAR).filter(|&i| {
        let word = clause[i];
        (word == "و" && clause[..i].iter().any(verb) && clause[i + 1..].iter().any(verb))
            || words::opens(word, language)
            || (words::opens_after_verb(word) && words::is_verb(clause[i - 1]))
    });
    good.min_by_key(|&i| (2 * i).abs_diff(clause.len()))
}

/// Writers leave commas out. This puts one where a long sentence needs a breath.
pub fn with_breaths(text: &str, language: Language) -> String {
    static CLAUSE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^،؛:.!؟?…\n«»(),;]+").unwrap());
    CLAUSE
        .replace_all(text, |found: &regex::Captures| {
            let clause = &found[0];
            let words: Vec<&str> = clause.split_whitespace().collect();
            let Some(at) = breath_in(&words, language) else { return clause.to_string() };
            let lead = &clause[..clause.len() - clause.trim_start().len()];
            let tail = &clause[clause.trim_end().len()..];
            let comma = if language == Language::Fa { '،' } else { ',' };
            format!("{lead}{}{comma} {}{tail}", words[..at].join(" "), words[at..].join(" "))
        })
        .into_owned()
}

/// Another spelling for a word, or its sounds between slashes: «/kæduje/».
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Replacement {
    pub word: String,
    #[serde(rename = "use")]
    pub spelling: String,
}

/// The text with other spellings. Only whole words are replaced.
pub fn respell(text: &str, replacements: &[Replacement]) -> String {
    let belongs = |c: Option<char>| c.is_some_and(|c| is_letter(c) || super::is_mark(c));
    replacements.iter().filter(|r| !r.word.is_empty()).fold(text.to_string(), |text, Replacement { word, spelling }| {
        let mut result = String::with_capacity(text.len());
        let mut done = 0;
        for (at, _) in text.match_indices(word.as_str()) {
            let end = at + word.len();
            if belongs(text[..at].chars().next_back()) || belongs(text[end..].chars().next()) {
                continue;
            }
            result.push_str(&text[done..at]);
            result.push_str(spelling);
            done = end;
        }
        result + &text[done..]
    })
}
