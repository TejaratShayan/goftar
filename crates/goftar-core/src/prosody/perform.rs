use super::score::{Kind, Score};
use crate::audio::{ending::ending_of, levels, percentile, seconds, shape::Splice, tempo::Pace, RATE};
use crate::text::{similarity, word_places};
use crate::{HeardWord, Language};

/// What has to be done to a sound so that it follows a score.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Phrasing {
    /// Each silence that is there, and how long it should be. Nothing is cut out of the speech.
    pub rests: Vec<Silence>,
    pub paces: Vec<Pace>,
    /// Ends of sentences that the voice ran through.
    pub missed: usize,
    /// Where each word of the score is said; empty when nothing was heard.
    pub places: Vec<(f64, f64)>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Silence {
    pub from: f64,
    pub to: f64,
    pub seconds: f64,
}

const BLOCK: f64 = 0.01; // seconds
const SILENT: f64 = 32.0; // dB under the loud parts
/// A silence is only made longer where the voice stops by itself. The recogniser tells a word up to half a second late, so where the
/// voice goes on, nobody knows the border well enough: of 216 silences that were let in at the quietest place near it, about 16 cut a
/// word in two.
const STOPS: f64 = 0.09; // seconds; the closure of «ت» or «چ» is mostly shorter
const LATE: (f64, f64) = (-0.12, 0.6); // seconds by which the next word is told after the silence before it
const UNSURE: f64 = 0.5; // seconds more around a border, in which a silence is not taken for a mistake
const STAYS: f64 = 0.03; // seconds on each side of a silence that belong to the sounds beside it
const HESITATES: f64 = 0.3; // seconds; a stop inside of a phrase that nobody asked for,
const HESITATION_LEFT: f64 = 0.15; // and what is left of it
const CLEARLY: f64 = 0.97; // likeness of what was heard to the text, from which it is sure that a stop is inside of a phrase
const TOO_LONG: f64 = 1.6; // times what is wanted
const EARLIER: f64 = 0.3; // seconds by which a word starts before it is told

pub fn phrasing_of(score: &Score, sound: &[f32], heard: &[HeardWord], language: Language) -> Phrasing {
    let length = seconds(sound);
    let loudness = levels(sound, (f64::from(RATE) * BLOCK) as usize);
    let Some(places) = word_places(&score.words, heard, length, language).filter(|_| !loudness.is_empty()) else {
        return Phrasing::default();
    };
    let silences: Vec<(f64, f64)> = silences_of(&loudness, percentile(&loudness, 0.95) - SILENT)
        .into_iter()
        .filter(|&(from, to)| from > 0.0 && to < length - BLOCK && to - from >= STOPS - 1e-9)
        .collect();
    let is_at = |(from, to): (f64, f64), word: usize, more: f64| {
        places.get(word + 1).is_some_and(|&(next, _)| {
            to > next - LATE.1 - more && to < next - LATE.0 + more && from > places[word].0 - EARLIER - more
        })
    };
    let mut result = Phrasing::default();
    // The silence after each word.
    let mut after: Vec<Option<(f64, f64)>> = vec![None; places.len()];
    let mut taken = vec![false; silences.len()];
    // The strongest borders choose their silence first: a comma nearby must not take it.
    let mut wanted: Vec<_> = score.rests.iter().collect();
    wanted.sort_by(|a, b| (b.kind == Kind::Exact).cmp(&(a.kind == Kind::Exact)).then(b.seconds.total_cmp(&a.seconds)));
    for rest in wanted {
        let own = (0..silences.len())
            .filter(|&i| !taken[i] && is_at(silences[i], rest.after, 0.0))
            .max_by(|&a, &b| (silences[a].1 - silences[a].0).total_cmp(&(silences[b].1 - silences[b].0)).then(b.cmp(&a)));
        let Some(own) = own else {
            result.missed += usize::from(matches!(rest.kind, Kind::Full | Kind::Exact));
            // Somebody asked for it, so it comes, at the quietest place near the border.
            if let (Kind::Exact, Some(&(next, _))) = (rest.kind, places.get(rest.after + 1)) {
                let at = crate::audio::quietest(sound, (next - 0.12).max(0.0), 0.12);
                result.rests.push(Silence { from: at, to: at, seconds: rest.seconds });
            }
            continue;
        };
        taken[own] = true;
        let (from, to) = silences[own];
        after[rest.after] = Some((from, to));
        let there = to - from;
        if rest.kind == Kind::Exact || there < rest.seconds || (rest.kind != Kind::Soft && there > rest.seconds * TOO_LONG) {
            result.rests.push(Silence { from, to, seconds: rest.seconds });
        }
    }
    // What is left stands inside of a phrase.
    let said: Vec<&str> = heard.iter().map(|word| word.text.as_str()).collect();
    if similarity(&score.words.join(" "), &said.join(" "), language) >= CLEARLY {
        for (i, &(from, to)) in silences.iter().enumerate() {
            let near = score.rests.iter().any(|rest| is_at((from, to), rest.after, UNSURE));
            if to - from >= HESITATES && !taken[i] && !near && places.last().is_some_and(|&(last, _)| to < last) {
                result.rests.push(Silence { from, to, seconds: HESITATION_LEFT });
            }
        }
    }
    for stretch in &score.stretches {
        let word = stretch.word;
        let Some(&(start, _)) = places.get(word) else { continue };
        // Beside a silence the end of a word is known; elsewhere it goes on until the next one is told.
        let until = after[word].map(|(from, _)| from).or_else(|| {
            (word == places.len() - 1).then(|| silences.iter().find(|(from, _)| *from > start).map_or(length, |(from, _)| *from))
        });
        if stretch.ending && until.is_none() {
            continue;
        }
        let to = until.unwrap_or_else(|| places[word + 1].0);
        let before = word.checked_sub(1).and_then(|before| after[before]).map_or(0.0, |(_, to)| to);
        let from = before.max(start.min(to - 0.1) - if until.is_none() { 0.0 } else { EARLIER });
        if to - from < 0.06 {
            continue;
        }
        let (from, to) = if stretch.ending { ending_of(sound, from, to) } else { (from, to) };
        result.paces.push(Pace { from, to, by: stretch.by, ending: stretch.ending });
    }
    result.rests.sort_by(|a, b| a.from.total_cmp(&b.from));
    result.paces.sort_by(|a, b| a.from.total_cmp(&b.from));
    result.places = places;
    result
}

fn silences_of(loudness: &[f64], under: f64) -> Vec<(f64, f64)> {
    let mut found = Vec::new();
    let mut from = 0;
    for i in 0..=loudness.len() {
        if i < loudness.len() && loudness[i] < under {
            continue;
        }
        if i > from {
            found.push((from as f64 * BLOCK, i as f64 * BLOCK));
        }
        from = i + 1;
    }
    found
}

impl Phrasing {
    /// The silences that are let in or shortened when the sound is said at `speed`, which stretches the silences that are there too.
    pub fn splices(&self, speed: f64) -> Vec<Splice> {
        self.rests
            .iter()
            .filter_map(|&Silence { from, to, seconds: wanted }| {
                let there = (to - from) / speed;
                let middle = (from + to) / 2.0;
                if there <= wanted {
                    return (wanted - there > 0.02).then_some(Splice { from: middle, to: middle, silence: wanted - there });
                }
                // The middle goes; the way in and out of the silence stays as the voice left it.
                let more = (to - from - 2.0 * STAYS).min((there - wanted) * speed);
                (more > 0.02).then_some(Splice { from: middle - more / 2.0, to: middle + more / 2.0, silence: 0.0 })
            })
            .collect()
    }
    /// Seconds of silence that the sound gets more.
    pub fn added(&self) -> f64 {
        self.rests.iter().map(|rest| rest.seconds - (rest.to - rest.from)).sum()
    }
}
