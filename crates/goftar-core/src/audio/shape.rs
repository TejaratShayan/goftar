//! Changes the pace, takes parts out and lets silences in. The sound itself is never changed, so every change can be taken back.

use super::{
    between, seconds,
    tempo::{stretch, Pace, Stretched},
    HZ,
};

/// A part of a sound that is taken out, with a silence in its place; an empty part only lets the silence in. In seconds of the sound as it was made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Splice {
    pub from: f64,
    pub to: f64,
    pub silence: f64,
}

const SOFT: f64 = 0.006; // seconds; a cut should not click

pub struct Shaped {
    pub sound: Vec<f32>,
    stretched: Stretched,
    /// Each part that was kept: where it starts in the result and in the stretched sound, and how long it is.
    parts: Vec<(f64, f64, f64)>,
}

pub fn shape(sound: &[f32], paces: &[Pace], speed: f64, splices: &[Splice]) -> Shaped {
    let mut stretched = stretch(sound, paces, speed);
    let source = std::mem::take(&mut stretched.sound);
    let whole = seconds(&source);
    let mut splices = splices.to_vec();
    splices.sort_by(|a, b| a.from.total_cmp(&b.from));
    let mut result = Vec::with_capacity(source.len());
    let mut parts = Vec::new();
    let mut done = 0.0;
    let mut keep = |result: &mut Vec<f32>, from: f64, to: f64, last: bool| {
        let part = between(&source, from, to);
        parts.push((seconds(result), from, seconds(part)));
        let size = (part.len() as f64 / 2.0).min(SOFT * HZ);
        result.extend(part.iter().enumerate().map(|(i, &x)| {
            let start = if from > 0.0 { i as f64 / size } else { 1.0 };
            let end = if last { 1.0 } else { (part.len() - 1 - i) as f64 / size };
            x * start.min(end).min(1.0) as f32
        }));
    };
    for splice in splices {
        let from = stretched.heard_at(splice.from).clamp(done, whole.max(done));
        let to = stretched.heard_at(splice.to).clamp(from, whole.max(from));
        keep(&mut result, done, from, false);
        result.resize(result.len() + (splice.silence.max(0.0) * HZ).round() as usize, 0.0);
        done = to;
    }
    keep(&mut result, done, whole, true);
    Shaped { sound: result, stretched, parts }
}

impl Shaped {
    /// The time in the sound as it was made that is heard at a time of the shaped one.
    pub fn source_at(&self, time: f64) -> f64 {
        let (here, there, length) = self.parts[self.parts.partition_point(|part| part.0 <= time).saturating_sub(1)];
        self.stretched.source_at(there + (time - here).clamp(0.0, length))
    }
    /// The other way round; what was taken out is heard, so to say, at the splice.
    pub fn heard_at(&self, time: f64) -> f64 {
        let there = self.stretched.heard_at(time);
        let (here, start, length) = self.parts[self.parts.partition_point(|part| part.1 <= there).saturating_sub(1)];
        here + (there - start).clamp(0.0, length)
    }
}
