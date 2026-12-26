//! What can be measured about a voice without understanding the words.

use super::{decibels, fft, levels, percentile, HZ, RATE};
use serde::Serialize;
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Traits {
    /// Median pitch in semitones above 1 Hz; none when the voice is too rough to measure.
    pub pitch: Option<f64>,
    /// How far the pitch moves between the thirds of the sound, in semitones.
    pub pitch_drift: f64,
    /// How far the tone colour moves between the thirds, in dB. Listeners hear it as another room.
    pub tone_drift: f64,
}

const FRAME: usize = 960; // 40 ms
/// Samples from one reading of the pitch to the next,
pub(crate) const PITCH_HOP: usize = 480;
/// and from the start of the sound to the middle of the first.
pub(crate) const PITCH_REACH: usize = FRAME;
const LOWEST: f64 = 65.0; // Hz
const HIGHEST: f64 = 500.0;
const BANDS: [f64; 5] = [300.0, 600.0, 1200.0, 2400.0, 4500.0]; // Hz
const WINDOW: usize = 2048;

pub fn semitones(hertz: f64) -> f64 {
    12.0 * hertz.log2()
}

/// Pitch in Hz every 20 ms, by normalised autocorrelation; nothing where there is no voice.
pub fn pitch_frames(sound: &[f32]) -> Vec<Option<f64>> {
    const SIZE: usize = 4096;
    let (shortest, longest) = ((HZ / HIGHEST) as usize, (HZ / LOWEST) as usize);
    let loud = percentile(&levels(sound, PITCH_HOP), 0.95) - 14.0;
    let read = |frame: &[f32]| {
        let mean = frame.iter().map(|&x| f64::from(x)).sum::<f64>() / frame.len() as f64;
        let (mut re, mut im) = (vec![0.0; SIZE], vec![0.0; SIZE]);
        re.iter_mut().zip(frame).for_each(|(r, &x)| *r = f64::from(x) - mean);
        let energy: f64 = re.iter().map(|x| x * x).sum();
        if decibels(energy / frame.len() as f64) < loud {
            return None;
        }
        let squares: Vec<f64> = (0..=longest).map(|i| re[frame.len() - 1 - i].powi(2)).collect();
        fft(&mut re, &mut im);
        for (r, i) in re.iter_mut().zip(&mut im) {
            (*r, *i) = (*r * *r + *i * *i, 0.0);
        }
        fft(&mut re, &mut im);
        let mut left = energy;
        let correlation: Vec<f64> = (0..=longest)
            .map(|lag| {
                let here = re[lag] / SIZE as f64 / (energy * left.max(1e-9)).sqrt();
                left -= squares[lag];
                here
            })
            .collect();
        let best = (shortest..=longest).fold(shortest, |best, lag| if correlation[lag] > correlation[best] { lag } else { best });
        if correlation[best] < 0.6 {
            return None;
        }
        // The first peak that is nearly as high: a later one is an octave too low.
        let first = (shortest + 1..best).find(|&lag| {
            let here = correlation[lag];
            here > 0.88 * correlation[best] && here >= correlation[lag - 1] && here >= correlation[lag + 1]
        });
        Some(HZ / first.unwrap_or(best) as f64)
    };
    sound.windows(2 * FRAME).step_by(PITCH_HOP).map(read).collect()
}

/// Average spectrum of the speech in dB at some frequencies, without its loudness.
pub fn tone_colour(sound: &[f32], bands: &[f64]) -> Vec<f64> {
    let window: Vec<f64> = (0..WINDOW).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f64 / WINDOW as f64).cos()).collect();
    let frames: Vec<(f64, Vec<f64>)> = sound
        .windows(WINDOW)
        .step_by(WINDOW / 2)
        .map(|frame| {
            let mut re: Vec<f64> = frame.iter().zip(&window).map(|(&x, w)| f64::from(x) * w).collect();
            let mut im = vec![0.0; WINDOW];
            fft(&mut re, &mut im);
            let power: Vec<f64> = re.iter().zip(&im).take(WINDOW / 2).map(|(r, i)| r * r + i * i).collect();
            (power.iter().sum(), power)
        })
        .collect();
    if frames.is_empty() {
        return vec![0.0; bands.len()];
    }
    let floor = percentile(&frames.iter().map(|frame| frame.0).collect::<Vec<_>>(), 0.95) / 100.0;
    let speech: Vec<&Vec<f64>> = frames.iter().filter(|frame| frame.0 >= floor).map(|frame| &frame.1).collect();
    let bin = |hertz: f64| hertz * WINDOW as f64 / HZ;
    let colour: Vec<f64> = bands
        .iter()
        .map(|centre| {
            let (from, to) = (bin(centre / 1.4).floor() as usize, bin(centre * 1.4).ceil() as usize);
            decibels(
                speech.iter().map(|power| power[from..to].iter().sum::<f64>()).sum::<f64>() / (speech.len() * (to - from)) as f64,
            )
        })
        .collect();
    let mean = colour.iter().sum::<f64>() / colour.len() as f64;
    colour.iter().map(|x| x - mean).collect()
}

fn range(values: impl IntoIterator<Item = f64>) -> f64 {
    let (low, high) = values.into_iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), x| (low.min(x), high.max(x)));
    (high - low).max(0.0)
}

pub fn measure(sound: &[f32]) -> Traits {
    let track: Vec<f64> = pitch_frames(sound).into_iter().flatten().map(semitones).collect();
    let third = track.len().div_ceil(3).max(1);
    let colours: Vec<Vec<f64>> =
        sound.chunks_exact((sound.len() / 3).max(1)).take(3).map(|part| tone_colour(part, &BANDS)).collect();
    Traits {
        pitch: (track.len() > 8).then(|| percentile(&track, 0.5)),
        pitch_drift: range(track.chunks(third).filter(|part| part.len() > 4).map(|part| percentile(part, 0.5))),
        tone_drift: (0..BANDS.len()).map(|band| range(colours.iter().map(|colour| colour[band]))).sum::<f64>()
            / BANDS.len() as f64,
    }
}

/// Whether the level stays the same for about 0.7 s. Speech moves by many dB from one syllable to the next; a speech model sometimes goes on
/// with seconds of steady hiss, which a recogniser does not notice.
pub fn hisses(sound: &[f32]) -> bool {
    let level = levels(sound, RATE as usize / 20);
    let mut run = 0;
    level.windows(8).any(|near| {
        let steady = range(near.iter().copied()) < 5.0 && near.iter().sum::<f64>() / 8.0 > -45.0;
        run = if steady { run + 1 } else { 0 };
        run >= 6
    })
}
