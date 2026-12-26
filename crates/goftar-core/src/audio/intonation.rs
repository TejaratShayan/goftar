//! Higher and lower by the same person (PSOLA).

use super::acoustics::{pitch_frames, PITCH_HOP, PITCH_REACH};
use super::HZ;
use std::f64::consts::PI;

/// A stretch in which the voice sounds without a break, in samples, and its period at each reading of the pitch.
struct Voiced {
    from: f64,
    to: f64,
    start: f64,
    periods: Vec<f64>,
}
impl Voiced {
    fn period_at(&self, at: f64) -> f64 {
        let place = ((at - self.start) / PITCH_HOP as f64).clamp(0.0, (self.periods.len() - 1) as f64);
        let k = place as usize;
        let now = self.periods[k];
        now + (self.periods.get(k + 1).copied().unwrap_or(now) - now) * place.fract()
    }
}

const FEWEST: usize = 3; // readings; fewer are a click or a mistake
const LEAP: f64 = 1.35; // from one reading to the next; more is a mistake of an octave, or another syllable

fn voiced_parts(sound: &[f32]) -> Vec<Voiced> {
    let frames = pitch_frames(sound);
    let mut parts = Vec::new();
    let mut run: Vec<f64> = Vec::new();
    for i in 0..=frames.len() {
        let now = frames.get(i).copied().flatten();
        let goes_on = matches!((now, run.last()), (Some(now), Some(before)) if (now / before).max(before / now) < LEAP);
        if !goes_on {
            if run.len() >= FEWEST {
                let start = ((i - run.len()) * PITCH_HOP + PITCH_REACH) as f64;
                parts.push(Voiced {
                    from: (start - PITCH_HOP as f64 / 2.0).max(0.0),
                    to: (start + (run.len() as f64 - 0.5) * PITCH_HOP as f64).min(sound.len() as f64),
                    start,
                    periods: run.iter().map(|hertz| HZ / hertz).collect(),
                });
            }
            run.clear();
        }
        run.extend(now);
    }
    parts
}

fn at(sound: &[f32], i: i64) -> f64 {
    usize::try_from(i).ok().and_then(|i| sound.get(i)).map_or(0.0, |&x| f64::from(x))
}

/// Where the wave goes on most like around `mark`, about one period further or back.
fn next_mark(sound: &[f32], mark: i64, period: f64, direction: i64) -> i64 {
    let half = (period / 2.0).round() as i64;
    let slack = (period * 0.15).round() as i64;
    let usual = mark + direction * period.round() as i64;
    let mut best = (f64::NEG_INFINITY, usual);
    for place in usual - slack..=usual + slack {
        let (mut alike, mut power) = (0.0, 1e-9);
        for i in -half..=half {
            let x = at(sound, place + i);
            alike += x * at(sound, mark + i);
            power += x * x;
        }
        let score = alike / f64::sqrt(power);
        if score > best.0 {
            best = (score, place);
        }
    }
    best.1
}

/// One mark for each swing of the vocal cords, all at the same moment of the swing.
fn marks_of(sound: &[f32], part: &Voiced) -> Vec<i64> {
    let middle = ((part.from + part.to) / 2.0).round();
    let around = (part.period_at(middle) / 2.0).round() as i64;
    let middle = middle as i64;
    let peak =
        (middle - around..=middle + around)
            .fold(middle, |peak, i| if at(sound, i).abs() > at(sound, peak).abs() { i } else { peak });
    let mut marks = Vec::new();
    let mut place = peak;
    while place as f64 > part.from {
        place = next_mark(sound, place, part.period_at(place as f64), -1);
        marks.push(place);
    }
    marks.reverse();
    marks.push(peak);
    place = peak;
    while (place as f64) < part.to {
        place = next_mark(sound, place, part.period_at(place as f64), 1);
        marks.push(place);
    }
    marks.retain(|&mark| mark as f64 >= part.from && mark as f64 <= part.to);
    marks
}

/// The same words by the same voice, higher or lower: the swings of the vocal cords come closer together or further apart, and each of them
/// keeps its form. So the size of the mouth stays, which playing a sound faster changes: that makes a child or a giant of a person.
/// Its length stays, and so does everything without a tone («س», «ش», breath, silence), sample for sample.
pub fn intoned(sound: &[f32], semitones: f64) -> Vec<f32> {
    let mut result = sound.to_vec();
    if semitones == 0.0 {
        return result;
    }
    let factor = 2f64.powf(semitones / 12.0);
    for part in voiced_parts(sound) {
        let marks = marks_of(sound, &part);
        if marks.len() < FEWEST {
            continue;
        }
        let (first, last) = (marks[0], marks[marks.len() - 1]);
        let size = (last - first + 1) as usize;
        let (mut made, mut weight) = (vec![0.0; size], vec![0.0; size]);
        let mut nearest = 0;
        let mut place = first as f64;
        while place <= last as f64 {
            while nearest + 1 < marks.len() && (marks[nearest + 1] as f64 - place).abs() <= (marks[nearest] as f64 - place).abs()
            {
                nearest += 1;
            }
            let mark = marks[nearest];
            let after = if nearest + 1 < marks.len() { marks[nearest + 1] - mark } else { mark - marks[nearest - 1] };
            let before = if nearest > 0 { mark - marks[nearest - 1] } else { after };
            let centre = place.round() as i64;
            for i in -before..=after {
                let Some(k) = usize::try_from(centre + i - first).ok().filter(|&k| k < size) else { continue };
                let share = 0.5 + 0.5 * (PI * i as f64 / if i < 0 { before } else { after } as f64).cos();
                made[k] += share * at(sound, mark + i);
                weight[k] += share;
            }
            place += after as f64 / factor;
        }
        // At both ends it goes over into the sound as it was.
        let edge = (size as f64 / 2.0).min((marks[1] - first) as f64);
        for i in 0..size {
            let share = (i as f64 / edge).min((size - 1 - i) as f64 / edge).min(1.0);
            let k = first as usize + i;
            result[k] = (f64::from(sound[k]) * (1.0 - share) + made[i] / f64::max(0.25, weight[i]) * share) as f32;
        }
    }
    result
}
