use super::words::{is_call, is_measure, is_number, is_turn, rest_of};
use crate::text::{
    markup::{Marked, Wish, WORD},
    spelling::{drawn_letters, with_breaths},
};
use crate::{Language, Mood};
use regex::Regex;
use std::sync::LazyLock;

/// How a text should be said: where it rests and which words are drawn out. It knows nothing of a sound; see [`super::perform`].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Score {
    pub words: Vec<String>,
    pub rests: Vec<Rest>,
    pub stretches: Vec<Stretch>,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Rest {
    /// The word before it, from 0.
    pub after: usize,
    pub seconds: f64,
    pub kind: Kind,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The writer did not ask for it: it is only made where the voice already gives way.
    Soft,
    /// At a mark inside of a sentence, or after a short call: «وای!» may run into what follows.
    Usual,
    /// The end of a sentence, where the voice has to come to rest.
    Full,
    /// `<break>`: somebody asked for just this silence.
    Exact,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Stretch {
    pub word: usize,
    pub by: f64,
    /// Only its last vowel.
    pub ending: bool,
}
#[derive(Clone, Copy, Debug)]
pub struct Manner {
    pub mood: Mood,
    /// Whoever tells the story leaves more time than the characters take.
    pub teller: bool,
    /// 1 is natural, less rests less, 0 only where a `<break>` asks for it.
    pub rests: f64,
}
impl Default for Manner {
    fn default() -> Self {
        Self { mood: Mood::Neutral, teller: false, rests: 1.0 }
    }
}

// Seconds. A teller of children's stories rests 0.3 to 1.05 s between phrases (Yang 2007).
const COMMA: f64 = 0.28;
const COUNT: f64 = 0.35;
const AGAIN: f64 = 0.12;
const COLON: f64 = 0.35;
const SENTENCE: f64 = 0.5;
const CALL: f64 = 0.35;
const TRAILING: f64 = 0.6;
const QUESTION: f64 = 0.65;
const TURN: f64 = 0.7;
const OTHERS: f64 = 0.8; // of the rests of the teller
const MOST: f64 = 2.2; // times; more sounds like a broken tape
const LETTER: f64 = 0.3; // of its length that a word gets for each letter too many

fn ends(mark: &str) -> bool {
    mark.contains(['!', '؟', '?', '…']) || STOP.is_match(mark)
}
/// A full stop, but not the one inside of «3.5» or "e.g": it has a space behind it.
static STOP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\.(?:\s|$|[»”)\x22])|\.\.").unwrap());

fn is_short_call(mark: &str, length: usize) -> bool {
    mark.contains('!') && !mark.contains(['؟', '?', '…']) && length <= 2
}

/// The words of a text, and what stands after each of them.
fn words_of(text: &str) -> (Vec<String>, Vec<&str>) {
    let found: Vec<_> = WORD.find_iter(text).collect();
    let marks =
        (0..found.len()).map(|i| &text[found[i].end()..found.get(i + 1).map_or(text.len(), |next| next.start())]).collect();
    (found.iter().map(|word| word.as_str().to_string()).collect(), marks)
}

pub fn score_of(marked: &Marked, manner: Manner, language: Language) -> Score {
    let Manner { mood, teller, rests: scale } = manner;
    let spaced = with_breaths(&marked.text, language);
    let (words, marks) = words_of(&spaced);
    // The commas that were added are those that the text itself does not have.
    let (_, written) = words_of(&marked.text);
    let factor = rest_of(mood) * if teller { 1.0 } else { OTHERS } * scale;
    let mut score = Score::default();
    let mut sentence = 0; // words so far
    for (i, word) in words.iter().enumerate() {
        sentence += 1;
        let mark = marks[i];
        let next = words.get(i + 1);
        let ends = ends(mark);
        let letters = drawn_letters(word);
        let lively = matches!(mood, Mood::Happy | Mood::Excited);
        let stretch = |by| Some(Stretch { word: i, by, ending: false });
        score.stretches.extend(if letters > 0 {
            stretch((1.0 + LETTER * (letters - 1) as f64).min(MOST))
        } else if is_call(word, language) && mark.contains(['!', '…', '،', ',']) {
            stretch(1.25)
        } else if (next == Some(word) && !ends && !is_number(word, language)) || (lively && is_measure(word, language)) {
            stretch(1.2)
        } else if mark.contains('…') {
            Some(Stretch { word: i, by: 1.3, ending: true })
        } else if matches!(mood, Mood::Soft | Mood::Sad) && ends {
            Some(Stretch { word: i, by: 1.15, ending: true })
        } else {
            None
        });
        let Some(next) = next else { continue };
        let said = sentence;
        if ends {
            sentence = 0;
        }
        if !(ends || mark.contains(['،', '؛', ':', ',', ';', '–', '—'])) {
            continue;
        }
        let seconds = if is_turn(next, language) {
            TURN
        } else if mark.contains('…') {
            TRAILING
        } else if mark.contains(['؟', '?']) {
            if teller {
                QUESTION
            } else {
                SENTENCE
            }
        } else if is_short_call(mark, said) {
            CALL
        } else if ends {
            SENTENCE
        } else if mark.contains([':', '؛', ';', '–', '—']) {
            COLON
        } else if word == next {
            AGAIN
        } else if is_number(word, language) && is_number(next, language) {
            COUNT
        } else {
            COMMA
        };
        let asked = written.get(i).is_some_and(|mark| mark.contains(|c: char| !c.is_whitespace() && !"«»\"()".contains(c)));
        let kind = match (asked, ends && !is_short_call(mark, said)) {
            (false, _) => Kind::Soft,
            (true, true) => Kind::Full,
            (true, false) => Kind::Usual,
        };
        if factor > 0.0 {
            score.rests.push(Rest { after: i, seconds: seconds * factor, kind });
        }
    }
    follow(&mut score, marked);
    score.words = words;
    score
}

/// What the writer asked for in tags comes before what the text suggests.
fn follow(score: &mut Score, marked: &Marked) {
    for wanted in &marked.breaks {
        score.rests.retain(|rest| rest.after != wanted.after);
        score.rests.push(Rest { after: wanted.after, seconds: wanted.seconds, kind: Kind::Exact });
    }
    for span in &marked.spans {
        if let Wish::Longer(by) = span.wish {
            score.stretches.retain(|stretch| !(span.from..span.to).contains(&stretch.word));
            score.stretches.extend((span.from..span.to).map(|word| Stretch { word, by, ending: false }));
        }
    }
}

/// Seconds between two lines: what was said last and what comes now decide how long. `same` tells whether one person says both.
pub fn rest_between(before: &str, now: &str, same: bool, language: Language) -> f64 {
    static ANNOUNCES: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"(?:^|\P{L})(?:گفت|پرسید|فریاد زد|داد زد|جواب داد|صدا زد|زمزمه کرد|said|asked|cried|shouted)(?:م|ی|ن|ند|یم)?[\s:،,]*$").unwrap()
    });
    static ASKS: LazyLock<Regex> = LazyLock::new(|| Regex::new("[؟?][!»\"]*$").unwrap());
    let text = before.trim_end();
    let usual = if text.ends_with(':') || ANNOUNCES.is_match(text) {
        0.3
    } else if ASKS.is_match(text) {
        if same {
            0.7
        } else {
            0.35
        }
    } else if same {
        0.4
    } else {
        0.45
    };
    let turns = WORD.find(now).is_some_and(|word| is_turn(word.as_str(), language));
    usual + if text.ends_with('…') { 0.25 } else { 0.0 } + if turns { 0.3 } else { 0.0 }
}
