//! From a text to a sound: several takes are made, checked and compared, and the best one is made to follow the text.

use crate::audio::{
    abruptness,
    acoustics::{hisses, measure, Traits},
    intonation::intoned,
    loudness::mastered,
    seconds,
    shape::shape,
    HZ,
};
use crate::prosody::{phrasing_of, score_of, Manner, Phrasing, Score};
use crate::text::{
    letters,
    markup::{self, Marked, Span, Wish, WORD},
    normalize,
    sentences::sentences,
    similarity,
    spelling::{respell, undrawn, with_breaths, Replacement},
    spoken_numbers,
};
use crate::{HeardWord, Language, Mood};
use serde::{Deserialize, Serialize};

/// A speech model with a voice. The text may have words in IPA between slashes.
pub trait Speaker {
    fn speak(&self, text: &str, seed: u64) -> Result<Vec<f32>, String>;
}
/// A recogniser that tells when each word is said.
pub trait Listener {
    fn words(&self, sound: &[f32]) -> Result<Vec<HeardWord>, String>;
}

/// Everything that can be asked of a sentence or a paragraph.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wishes {
    pub language: Language,
    pub mood: Mood,
    /// A narrator rests longer than a character.
    pub teller: bool,
    /// How much of a natural rest is made: 0 none, 1 natural, 1.4 deliberate. At most 3.
    pub rests: f64,
    /// 1 is as the model says it, 0.8 slower. Without it only `words_per_minute` slows a take down.
    pub speed: Option<f64>,
    /// The fastest reading that is accepted; a faster take is slowed down, by a third at most.
    pub words_per_minute: Option<f64>,
    /// Semitones, by the same person.
    pub pitch: f64,
    /// LUFS of the result; `null` leaves the level alone.
    pub loudness: Option<f64>,
    /// How many good takes are compared. More is better and slower.
    pub takes: u32,
    pub seed: u64,
    /// Other spellings, or sounds: `{"word": "کدوی", "use": "/kæduje/"}`.
    pub pronunciations: Vec<Replacement>,
    /// Whether `<break>`, `<prosody>`, `<emphasis>` and `<phoneme>` in the text are commands.
    pub markup: bool,
}
impl Default for Wishes {
    fn default() -> Self {
        Self {
            language: Language::Fa,
            mood: Mood::Neutral,
            teller: false,
            rests: 1.0,
            speed: None,
            words_per_minute: None,
            pitch: 0.0,
            loudness: Some(-18.0),
            takes: 2,
            seed: 1,
            pronunciations: Vec::new(),
            markup: true,
        }
    }
}
impl Wishes {
    fn check(&self) -> Result<(), String> {
        let within = |name: &str, value: f64, least: f64, most: f64| {
            if (least..=most).contains(&value) {
                Ok(())
            } else {
                Err(format!("{name} must be from {least} to {most}, not {value}"))
            }
        };
        within("rests", self.rests, 0.0, 3.0)?;
        within("speed", self.speed.unwrap_or(1.0), 0.5, 2.0)?;
        within("words_per_minute", self.words_per_minute.unwrap_or(100.0), 40.0, 400.0)?;
        within("pitch", self.pitch, -12.0, 12.0)?;
        within("loudness", self.loudness.unwrap_or(-18.0), -50.0, -5.0)?;
        within("takes", self.takes.into(), 1.0, 20.0)
    }
    /// Fails when something is asked that can only be done to a whole sentence, not while the model is still speaking.
    pub fn check_live(&self) -> Result<(), String> {
        let asked = [
            ("speed", self.speed.is_some()),
            ("words_per_minute", self.words_per_minute.is_some()),
            ("pitch", self.pitch != 0.0),
        ];
        match asked.iter().find(|(_, asked)| *asked) {
            Some((name, _)) => Err(format!("{name} needs whole sentences: stream with check on, or leave {name} out")),
            None => Ok(()),
        }
    }
}

/// What was found out about the take that was chosen.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Report {
    pub seed: u64,
    /// How many takes were made.
    pub tried: u32,
    /// What the recogniser heard, and how much that is like the text: 1 is every letter. Nothing without a recogniser.
    pub heard: Option<String>,
    pub accuracy: Option<f64>,
    /// Whether the take can be used without listening: right words, no hiss, a usual length.
    pub sound: bool,
    /// Ends of sentences that the voice ran through.
    pub missed_rests: usize,
    /// Questions that sound like plain sentences.
    pub flat_questions: usize,
    pub hiss: bool,
    pub speed: f64,
    pub traits: Traits,
    /// What could not be done as it was asked.
    pub warnings: Vec<String>,
}
impl Report {
    /// Of a sound that goes out while the model still speaks, so nothing was found out about it.
    pub fn live(seed: u64) -> Self {
        Self { seed, tried: 1, speed: 1.0, ..Self::default() }
    }
}
#[derive(Clone, Debug)]
pub struct Spoken {
    /// 24 kHz, mono.
    pub sound: Vec<f32>,
    /// Each word of the text and when it is said in `sound`; empty without a recogniser.
    pub words: Vec<HeardWord>,
    pub report: Report,
}

/// A text that is ready to be said.
pub struct Prepared {
    marked: Marked,
    score: Score,
    /// What the model reads: without letters that are drawn out, with a comma for each breath, and with sounds in place of words.
    pub for_model: String,
}

/// Fails when a wish is out of range or a tag is not understood.
pub fn prepare(text: &str, wishes: &Wishes) -> Result<Prepared, String> {
    wishes.check()?;
    let language = wishes.language;
    let (sounds, spellings): (Vec<_>, Vec<_>) = wishes
        .pronunciations
        .iter()
        .cloned()
        .partition(|r| r.spelling.len() > 2 && r.spelling.starts_with('/') && r.spelling.ends_with('/'));
    let write = |part: &str| spoken_numbers(&respell(&normalize(part), &spellings), language);
    let mut marked =
        if wishes.markup { markup::parse(text, write)? } else { Marked { text: write(text).trim().into(), ..Marked::default() } };
    let words: Vec<&str> = WORD.find_iter(&marked.text).map(|word| word.as_str()).collect();
    if words.is_empty() {
        return Err("There is no word to say".into());
    }
    let by_word = words.iter().enumerate().filter_map(|(i, word)| {
        let sound = sounds.iter().find(|r| r.word == *word)?;
        let told = marked.spans.iter().any(|span| span.from == i && matches!(span.wish, Wish::Sounds(_)));
        (!told).then(|| Span { from: i, to: i + 1, wish: Wish::Sounds(sound.spelling.trim_matches('/').into()) })
    });
    let by_word: Vec<Span> = by_word.collect();
    marked.spans.extend(by_word);
    let manner = Manner { mood: wishes.mood, teller: wishes.teller, rests: wishes.rests };
    let score = score_of(&marked, manner, language);
    let mut index = 0;
    let spaced = with_breaths(&marked.text, language);
    let said = WORD.replace_all(&spaced, |word: &regex::Captures| {
        index += 1;
        let ipa = marked.spans.iter().find_map(|span| match &span.wish {
            Wish::Sounds(ipa) if span.from + 1 == index => Some(ipa),
            _ => None,
        });
        ipa.map_or_else(|| undrawn(&word[0]), |ipa| format!("/{ipa}/"))
    });
    let for_model = said.into_owned();
    Ok(Prepared { marked, score, for_model })
}

struct Take {
    sound: Vec<f32>,
    heard: Vec<HeardWord>,
    phrasing: Phrasing,
    report: Report,
    flaws: f64,
}

const ACCURATE: f64 = 0.9;
const CALM: f64 = 1.25; // the pace that suits a story

/// How many questions of the text were not heard as questions. A recogniser sets «؟» by the melody as well as by the words: of four takes of
/// «کمکم می‌کنی؟», TinyASR heard two as plain sentences, as the listener did. A question whose last word was not heard is left out.
pub fn flat_questions(text: &str, heard: &str, language: Language) -> usize {
    let words = |text: &str| -> Vec<(Vec<char>, bool)> {
        let found: Vec<_> = WORD.find_iter(text).collect();
        let after = |i: usize| &text[found[i].end()..found.get(i + 1).map_or(text.len(), |next| next.start())];
        (0..found.len()).map(|i| (letters(found[i].as_str(), language), after(i).contains(['؟', '?']))).collect()
    };
    let mut left = words(heard);
    let mut flat = 0;
    for (word, _) in words(text).into_iter().filter(|(_, asks)| *asks) {
        let same = |asks: bool| left.iter().position(|one| one.0 == word && one.1 == asks);
        let Some(at) = same(true).or_else(|| same(false)) else { continue };
        flat += usize::from(!left.remove(at).1);
    }
    flat
}

/// How long a text usually takes to say, in seconds.
fn usual_length(prepared: &Prepared, language: Language) -> f64 {
    const LETTERS_A_SECOND: f64 = 11.0;
    const REST: f64 = 0.4; // seconds at a mark inside of a line
    (letters(&prepared.marked.text, language).len() as f64 / LETTERS_A_SECOND + prepared.score.rests.len() as f64 * REST).max(0.6)
}

fn assess(prepared: &Prepared, sound: Vec<f32>, heard: Option<Vec<HeardWord>>, seed: u64, language: Language) -> Take {
    let text = &prepared.marked.text;
    let said = heard.as_ref().map(|words| words.iter().map(|word| word.text.as_str()).collect::<Vec<_>>().join(" "));
    let heard = heard.unwrap_or_default();
    let phrasing = phrasing_of(&prepared.score, &sound, &heard, language);
    let accuracy = said.as_ref().map(|said| similarity(text, said, language));
    let pace = seconds(&sound) / usual_length(prepared, language);
    let hiss = hisses(&sound);
    let traits = measure(&sound);
    let flat = said.as_ref().map_or(0, |said| flat_questions(text, said, language));
    let fit = !hiss && accuracy.unwrap_or(1.0) >= ACCURATE && pace > 0.55 && pace < 2.2;
    // In the unit of the pitch: one semitone is one point.
    let flaws = if fit { 0.0 } else { 50.0 }
        + if hiss { 50.0 } else { 0.0 }
        + (1.0 - accuracy.unwrap_or(1.0)) * 60.0
        + flat as f64 * 6.0
        + phrasing.missed as f64 * 2.0
        + (pace / CALM).max(0.01).log2().abs() * 1.5
        + traits.pitch_drift * 0.5
        + traits.tone_drift * 0.4
        + abruptness(&sound) * 5.0
        + if traits.pitch.is_none() { 2.0 } else { 0.0 };
    let report = Report {
        seed,
        heard: said,
        accuracy,
        sound: fit,
        missed_rests: phrasing.missed,
        flat_questions: flat,
        hiss,
        traits,
        ..Report::default()
    };
    Take { sound, heard, phrasing, report, flaws }
}

const MORE: u32 = 3; // takes that are made beyond what was asked for when some are not good

const LEAST_REST: f64 = 0.11; // seconds between two parts of a stream

/// The takes of a text: tells which one to make next, compares them, and makes the best one follow the text. Whoever has a model that
/// answers later, as in a browser, goes through it by hand; [`say`] is for the others.
pub struct Takes {
    prepared: Prepared,
    wishes: Wishes,
    tried: u32,
    good: u32,
    best: Option<Take>,
    /// Seconds of silence behind it.
    rest: f64,
}
impl Takes {
    pub fn new(text: &str, wishes: Wishes) -> Result<Self, String> {
        Ok(Self { prepared: prepare(text, &wishes)?, wishes, tried: 0, good: 0, best: None, rest: 0.0 })
    }
    /// A text sentence by sentence, for a stream. Each one ends with the rest that the whole text has there. Mistakes anywhere in the text
    /// are told now, not in the middle of the speech.
    pub fn parts(text: &str, wishes: &Wishes) -> Result<Vec<Self>, String> {
        let whole = prepare(text, wishes)?.score;
        let mut parts = sentences(text, wishes.markup)
            .into_iter()
            .map(|part| Self::new(part, wishes.clone()))
            .collect::<Result<Vec<_>, _>>()?;
        let mut words = 0;
        for part in &mut parts {
            words += part.prepared.score.words.len();
            if words < whole.words.len() {
                part.rest =
                    whole.rests.iter().find(|rest| rest.after + 1 == words).map_or(0.0, |rest| rest.seconds).max(LEAST_REST);
            }
        }
        Ok(parts)
    }
    /// The silence behind it, as samples.
    pub fn rest(&self) -> Vec<f32> {
        vec![0.0; (self.rest * HZ) as usize]
    }
    /// What the model reads.
    pub fn for_model(&self) -> &str {
        &self.prepared.for_model
    }
    /// The seed of the take that is still needed, if any.
    pub fn next_seed(&self) -> Option<u64> {
        let needed = self.good < self.wishes.takes && self.tried < self.wishes.takes + MORE;
        needed.then(|| self.wishes.seed.wrapping_add(u64::from(self.tried)))
    }
    /// Without `heard` takes are compared by their sound only, and rests stay as the model made them.
    pub fn add(&mut self, seed: u64, sound: Vec<f32>, heard: Option<Vec<HeardWord>>) {
        self.tried += 1;
        if sound.is_empty() {
            return;
        }
        let take = assess(&self.prepared, sound, heard, seed, self.wishes.language);
        self.good += u32::from(take.report.sound);
        if self.best.as_ref().is_none_or(|best| take.flaws < best.flaws) {
            self.best = Some(take);
        }
    }
    pub fn finish(self) -> Result<Spoken, String> {
        let mut take = self.best.ok_or("The model made no sound")?;
        take.report.tried = self.tried;
        let mut spoken = finish(&self.prepared, take, &self.wishes);
        spoken.sound.resize(spoken.sound.len() + (self.rest * HZ) as usize, 0.0);
        Ok(spoken)
    }
    /// Makes all the takes that are needed.
    pub fn run(mut self, speaker: &dyn Speaker, listener: Option<&dyn Listener>) -> Result<Spoken, String> {
        while let Some(seed) = self.next_seed() {
            let sound = speaker.speak(self.for_model(), seed)?;
            let heard = listener.filter(|_| !sound.is_empty()).map(|listener| listener.words(&sound)).transpose()?;
            self.add(seed, sound, heard);
        }
        self.finish()
    }
}

pub fn say(text: &str, wishes: &Wishes, speaker: &dyn Speaker, listener: Option<&dyn Listener>) -> Result<Spoken, String> {
    Takes::new(text, wishes.clone())?.run(speaker, listener)
}

/// Makes a sound that exists already follow its text: a recording, or the work of any other speech model.
pub fn follow(text: &str, wishes: &Wishes, sound: Vec<f32>, heard: Vec<HeardWord>) -> Result<Spoken, String> {
    let mut takes = Takes::new(text, wishes.clone())?;
    takes.add(0, sound, Some(heard));
    takes.finish()
}

const SLOWEST: f64 = 0.7; // slower than this a voice sounds drawn out
const FEWEST: usize = 3; // words; a call may be fast

fn finish(prepared: &Prepared, take: Take, wishes: &Wishes) -> Spoken {
    let Take { mut sound, heard, phrasing, mut report, .. } = take;
    let words = &prepared.score.words;
    if phrasing.places.is_empty()
        && !(prepared.marked.breaks.is_empty() && prepared.marked.spans.iter().all(|s| matches!(s.wish, Wish::Sounds(_))))
    {
        report.warnings.push(
            if report.heard.is_some() {
                "No word was heard, so the tags of the text were not followed"
            } else {
                "The tags of the text need a recogniser, so they were not followed"
            }
            .into(),
        );
    }
    if wishes.pitch != 0.0 {
        sound = intoned(&sound, wishes.pitch);
    }
    for span in &prepared.marked.spans {
        let (Some(&(from, _)), Some(&(last, end))) = (phrasing.places.get(span.from), phrasing.places.get(span.to - 1)) else {
            continue;
        };
        // The end of a word is told too early; it goes on until the next one starts.
        let next = phrasing.places.get(span.to).map_or(seconds(&sound), |place| place.0);
        change(&mut sound, from, next.min(end.max(last) + 0.6), &span.wish);
    }
    let speed = wishes.speed.unwrap_or_else(|| match wishes.words_per_minute {
        Some(most) if words.len() >= FEWEST => {
            let pace = words.len() as f64 * 60.0 / (seconds(&sound) + phrasing.added()).max(0.1);
            (most / pace).clamp(SLOWEST, 1.0)
        }
        _ => 1.0,
    });
    report.speed = speed;
    let shaped = shape(&sound, &phrasing.paces, speed, &phrasing.splices(speed));
    // A word is over where the silence after it starts; the recogniser often tells its end where the next one starts.
    let place = |from: f64, to: f64| {
        let silence = phrasing.rests.iter().map(|rest| rest.from).find(|&at| at > from && at <= to);
        (shaped.heard_at(from), shaped.heard_at(silence.map_or(to, |at| (at - 0.001).max(from))))
    };
    let words = if phrasing.places.is_empty() {
        heard.into_iter().map(|word| (word.text, (word.start, word.end))).collect::<Vec<_>>()
    } else {
        words.iter().cloned().zip(phrasing.places.iter().copied()).collect()
    };
    let words = words
        .into_iter()
        .map(|(text, (from, to))| {
            let (start, end) = place(from, to);
            HeardWord { text, start, end }
        })
        .collect();
    let sound = match wishes.loudness {
        Some(target) => mastered(&shaped.sound, target),
        None => shaped.sound,
    };
    Spoken { sound, words, report }
}

/// Another pitch or level for a part of a sound. Both go over softly into what is around it.
fn change(sound: &mut [f32], from: f64, to: f64, wish: &Wish) {
    const SOFT: f64 = 0.02; // seconds
    let at = |time: f64| ((time * HZ) as usize).min(sound.len());
    let (from, to) = (at(from), at(to));
    if to <= from {
        return;
    }
    let part = &mut sound[from..to];
    match *wish {
        Wish::Semitones(tones) => {
            let changed = intoned(part, tones);
            part.copy_from_slice(&changed);
        }
        Wish::Decibels(level) => {
            let gain = 10f64.powf(level / 20.0);
            let size = part.len();
            for (i, x) in part.iter_mut().enumerate() {
                let share = (i.min(size - 1 - i) as f64 / (SOFT * HZ)).min(1.0);
                *x *= (1.0 + (gain - 1.0) * share) as f32;
            }
        }
        Wish::Longer(_) | Wish::Sounds(_) => {}
    }
}
