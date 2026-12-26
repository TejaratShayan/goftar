//! The choice of takes with a speaker and a listener that are made up.

use goftar_core::audio::{seconds, RATE};
use goftar_core::speech::{follow, say, Listener, Speaker, Wishes};
use goftar_core::HeardWord;
use std::cell::{Cell, RefCell};
use std::f64::consts::TAU;

const TEXT: &str = "صبر کن. من هم میام.";
const WORD: f64 = 0.35; // seconds

/// Hums once for every word. The voice stops for a moment after each, or runs on.
fn hum(words: usize, stops: bool) -> Vec<f32> {
    let length = words as f64 * WORD;
    let one = |time: f64| (TAU * 140.0 * time).sin() * 0.3 * (0.15 + (std::f64::consts::PI * (time / WORD).fract()).sin());
    let says = |time: f64| !stops || (time / WORD).fract() < 0.7;
    (0..(length * f64::from(RATE)) as usize)
        .map(|i| i as f64 / f64::from(RATE))
        .map(|time| if says(time) { one(time) as f32 } else { 0.0 })
        .collect()
}
fn heard(text: &str) -> Vec<HeardWord> {
    let place = |i: usize| (i as f64 * WORD + 0.03, (i + 1) as f64 * WORD - 0.03);
    text.split_whitespace()
        .enumerate()
        .map(|(i, word)| HeardWord { text: word.into(), start: place(i).0, end: place(i).1 })
        .collect()
}

#[derive(Default)]
struct Hummer {
    stops: bool,
    read: RefCell<Vec<(String, u64)>>,
}
impl Speaker for Hummer {
    fn speak(&self, text: &str, seed: u64) -> Result<Vec<f32>, String> {
        self.read.borrow_mut().push((text.into(), seed));
        Ok(hum(TEXT.split_whitespace().count(), self.stops))
    }
}
/// Hears nonsense a few times, then what was written.
struct Ears {
    wrong: Cell<u32>,
}
impl Listener for Ears {
    fn words(&self, _: &[f32]) -> Result<Vec<HeardWord>, String> {
        let left = self.wrong.get();
        self.wrong.set(left.saturating_sub(1));
        Ok(heard(if left > 0 { "یه چیز کاملا دیگه بود" } else { TEXT }))
    }
}
fn ears(wrong: u32) -> Ears {
    Ears { wrong: Cell::new(wrong) }
}

#[test]
fn a_take_with_wrong_words_is_made_again() {
    let speaker = Hummer::default();
    let spoken = say(TEXT, &Wishes { takes: 1, seed: 7, ..Wishes::default() }, &speaker, Some(&ears(1))).unwrap();
    assert_eq!(speaker.read.borrow().iter().map(|take| take.1).collect::<Vec<_>>(), [7, 8]);
    assert_eq!((spoken.report.seed, spoken.report.tried, spoken.report.sound), (8, 2, true));
}

#[test]
fn it_gives_up_with_the_best_and_says_so() {
    let spoken = say(TEXT, &Wishes { takes: 1, ..Wishes::default() }, &Hummer::default(), Some(&ears(99))).unwrap();
    assert_eq!(spoken.report.tried, 4);
    assert!(!spoken.report.sound);
}

#[test]
fn a_rest_that_is_too_short_gets_longer() {
    let wishes = Wishes { takes: 1, ..Wishes::default() };
    let speaker = Hummer { stops: true, ..Hummer::default() };
    let with = say(TEXT, &wishes, &speaker, Some(&ears(0))).unwrap();
    let without = say(TEXT, &Wishes { rests: 0.0, ..wishes }, &speaker, Some(&ears(0))).unwrap();
    assert_eq!(with.report.missed_rests, 0);
    assert!(seconds(&with.sound) > seconds(&without.sound) + 0.1);
    let gap = with.words[2].start - without.words[2].start;
    assert!(gap > 0.1, "the words after the rest come later, not by {gap}");
}

#[test]
fn a_rest_that_the_voice_ran_through_is_told_and_not_cut_into_the_words() {
    let spoken = say(TEXT, &Wishes { takes: 1, ..Wishes::default() }, &Hummer::default(), Some(&ears(0))).unwrap();
    assert_eq!(spoken.report.missed_rests, 1);
}

#[test]
fn a_break_of_the_text_is_as_long_as_it_says() {
    let wishes = Wishes { takes: 1, rests: 0.0, ..Wishes::default() };
    let said = |text: &str| say(text, &wishes, &Hummer::default(), Some(&ears(0))).unwrap();
    let (with, without) = (said("صبر کن<break time=\"1s\"/>. من هم میام."), said(TEXT));
    let more = seconds(&with.sound) - seconds(&without.sound);
    assert!((0.7..1.1).contains(&more), "{more}");
    let gap = with.words[2].start - with.words[1].end;
    assert!(gap > 0.9, "the word before the silence is over when it starts, but only {gap} s are between them");
}

#[test]
fn without_a_listener_tags_are_not_followed_and_that_is_told() {
    let tagged = "صبر کن<break time=\"1s\"/> من هم میام.";
    let spoken = say(tagged, &Wishes::default(), &Hummer::default(), None).unwrap();
    assert_eq!(spoken.report.warnings.len(), 1);
    assert_eq!(spoken.report.accuracy, None);
}

#[test]
fn a_recording_is_made_to_follow_its_text() {
    let spoken = follow(TEXT, &Wishes { speed: Some(0.8), rests: 0.0, ..Wishes::default() }, hum(5, false), heard(TEXT)).unwrap();
    let wanted = 5.0 * WORD / 0.8;
    assert!((seconds(&spoken.sound) - wanted).abs() < 0.15, "{} instead of {wanted}", seconds(&spoken.sound));
    assert_eq!(spoken.words.len(), 5);
}

#[test]
fn wishes_out_of_range_are_refused() {
    let refused = |wishes: Wishes| say(TEXT, &wishes, &Hummer::default(), None).unwrap_err();
    assert!(refused(Wishes { speed: Some(9.0), ..Wishes::default() }).starts_with("speed must be"));
    assert!(refused(Wishes { takes: 0, ..Wishes::default() }).starts_with("takes must be"));
}

#[test]
fn a_misspelt_wish_is_refused() {
    assert!(serde_json::from_str::<Wishes>(r#"{"takess": 3}"#).is_err());
}
