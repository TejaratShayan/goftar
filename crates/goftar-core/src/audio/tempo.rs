//! Longer and shorter without another pitch (WSOLA).

use super::{levels, seconds, HZ, RATE};
use std::f64::consts::PI;

/// A part of a sound that takes longer or shorter, in seconds of the sound as it was made; 1 is as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub from: f64,
    pub to: f64,
    pub by: f64,
    /// Only the last vowel of it.
    pub ending: bool,
}

const BLOCK: usize = RATE as usize / 200;
const HOP: usize = RATE as usize / 80;
const REACH: usize = RATE as usize / 100; // samples by which a piece may move to fit its neighbour; more than one period of a deep voice
const LOW: f64 = 900.0; // Hz; vowels have their strength below, «ز» and «ش» above
const ENDING: usize = 24; // blocks; a short vowel takes about 0.12 s
const RANGE: f64 = 14.0; // dB under the loudest vowel that still belong to vowels

/// How much of the change each block of a word takes: people draw out vowels, not consonants.
fn vowels(word: &[f32]) -> Vec<f64> {
    let share = 1.0 - (-2.0 * PI * LOW / HZ).exp();
    let (mut once, mut twice) = (0.0, 0.0);
    let low: Vec<f32> = word
        .iter()
        .map(|&x| {
            once += share * (f64::from(x) - once);
            twice += share * (once - twice);
            twice as f32
        })
        .collect();
    let loudness = levels(&low, BLOCK);
    let top = loudness.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    loudness.iter().map(|db| (1.0 - (top - db) / RANGE).max(0.0)).collect()
}

/// For every block of the sound, how many times its length it gets.
fn rates(sound: &[f32], paces: &[Pace], speed: f64) -> Vec<f64> {
    let mut result = vec![1.0 / speed; sound.len().div_ceil(BLOCK)];
    for pace in paces {
        let first = ((pace.from * HZ / BLOCK as f64).round().max(0.0) as usize).min(sound.len() / BLOCK);
        let end = ((pace.to * HZ).round().max(0.0) as usize).clamp(first * BLOCK, sound.len());
        let mut weights = vowels(&sound[first * BLOCK..end]);
        let mut size = weights.len();
        if pace.ending {
            // A «ـِ» follows other vowels without a gap («کوچولویِ»), so its length is what tells it apart.
            let last = weights.iter().rposition(|&weight| weight > 0.25).map_or(0, |i| i + 1);
            weights.iter_mut().enumerate().filter(|(i, _)| *i >= last || i + ENDING < last).for_each(|(_, weight)| *weight = 0.0);
            size = size.min(ENDING);
        }
        let sum: f64 = weights.iter().sum();
        if sum > 0.0 {
            for (rate, weight) in result[first..].iter_mut().zip(weights) {
                // Shortening may not take away more than there is.
                *rate *= (1.0 + (pace.by - 1.0) * size as f64 * weight / sum).max(0.35);
            }
        }
    }
    result
}

/// How much the sound after `at` is like the one after `natural`.
fn likeness(sound: &[f32], natural: usize, at: usize, step: usize) -> f32 {
    let (mut alike, mut power) = (0.0, 1e-9);
    for (x, y) in sound[at..at + 2 * HOP].iter().zip(&sound[natural..natural + 2 * HOP]).step_by(step) {
        alike += x * y;
        power += x * x;
    }
    alike / power.sqrt()
}
/// The place near `target` where the sound goes on most like after `natural`: first roughly, then to the sample.
fn fitting(sound: &[f32], natural: usize, target: usize, end: usize) -> usize {
    const COARSE: usize = 3; // samples between two places that are tried first
    let search = |middle: usize, reach: usize, stride: usize, step: usize| {
        let mut best = (f32::NEG_INFINITY, middle);
        for at in (middle.saturating_sub(reach)..=(middle + reach).min(end)).step_by(stride) {
            let score = likeness(sound, natural, at, step);
            if score > best.0 {
                best = (score, at);
            }
        }
        best.1
    };
    search(search(target, REACH, COARSE, 4), COARSE, 1, 2)
}

/// A sound with another length, and which time became which.
pub struct Stretched {
    pub sound: Vec<f32>,
    /// Where each hop of the new sound comes from, in seconds; empty when nothing was changed.
    places: Vec<f64>,
    length: f64,
}

impl Stretched {
    /// The time of the first sound that is heard at a time of the new one.
    pub fn source_at(&self, time: f64) -> f64 {
        if self.places.is_empty() {
            return time;
        }
        let step = HOP as f64 / HZ;
        let k = ((time / step).max(0.0) as usize).min(self.places.len() - 1);
        self.places[k] + (self.end_of(k) - self.places[k]) * (time / step - k as f64).clamp(0.0, 1.0)
    }
    /// The other way round.
    pub fn heard_at(&self, time: f64) -> f64 {
        if self.places.is_empty() {
            return time;
        }
        let k = self.places.partition_point(|&place| place <= time).saturating_sub(1);
        let share = (time - self.places[k]) / (self.end_of(k) - self.places[k]).max(1e-9);
        (k as f64 + share.clamp(0.0, 1.0)) * HOP as f64 / HZ
    }
    fn end_of(&self, k: usize) -> f64 {
        self.places.get(k + 1).copied().unwrap_or(self.length)
    }
}

/// Changes how long parts of a sound take, or all of it, without changing its pitch. At the usual pace it stays as it is, sample for sample.
pub fn stretch(sound: &[f32], paces: &[Pace], speed: f64) -> Stretched {
    let wanted: Vec<Pace> = paces.iter().copied().filter(|pace| pace.by != 1.0 && pace.to > pace.from).collect();
    let length = seconds(sound);
    if (wanted.is_empty() && speed == 1.0) || sound.is_empty() {
        return Stretched { sound: sound.to_vec(), places: Vec::new(), length };
    }
    let rates = rates(sound, &wanted, speed);
    // Silence after the end, so that a piece can always be read.
    let mut padded = sound.to_vec();
    padded.resize(sound.len() + REACH + 4 * HOP, 0.0);
    let (mut pieces, mut places) = (Vec::new(), Vec::new());
    let mut place = 0.0; // in the sound as it was, for the next piece
    let mut natural: usize = 0;
    while place < sound.len() as f64 {
        let rate = rates[place as usize / BLOCK];
        let target = (place.round() as usize).min(sound.len() - 1);
        let piece = if rate == 1.0 && natural.abs_diff(target) <= REACH {
            natural
        } else {
            fitting(&padded, natural.min(sound.len() + REACH + HOP), target, sound.len() - 1)
        };
        pieces.push(piece);
        places.push(place / HZ);
        natural = piece + HOP;
        place += HOP as f64 / rate;
    }
    let fade: Vec<f32> = (0..HOP).map(|i| (0.5 + 0.5 * (PI * i as f64 / HOP as f64).cos()) as f32).collect();
    let mut result = Vec::with_capacity(pieces.len() * HOP);
    // Each piece goes over into the next one along a raised cosine; the two always add up to one.
    for (k, &start) in pieces.iter().enumerate() {
        let before = if k > 0 { pieces[k - 1] + HOP } else { start };
        result.extend((0..HOP).map(|i| padded[start + i] + (padded[before + i] - padded[start + i]) * fade[i]));
    }
    Stretched { sound: result, places, length }
}
