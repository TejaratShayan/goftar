//! Measuring and changing sounds. Every sound is mono, 24 kHz, in [-1, 1].

pub mod acoustics;
pub mod ending;
pub mod intonation;
pub mod loudness;
pub mod shape;
pub mod tempo;
pub mod wav;

use std::f64::consts::PI;

pub const RATE: u32 = 24_000;
pub(crate) const HZ: f64 = RATE as f64;

pub fn seconds(sound: &[f32]) -> f64 {
    sound.len() as f64 / HZ
}
pub(crate) fn decibels(power: f64) -> f64 {
    10.0 * (power + 1e-12).log10()
}
pub(crate) fn mean_square(sound: &[f32]) -> f64 {
    sound.iter().map(|&x| f64::from(x).powi(2)).sum::<f64>() / sound.len().max(1) as f64
}
/// Level in dB of each whole block of `size` samples.
pub fn levels(sound: &[f32], size: usize) -> Vec<f64> {
    sound.chunks_exact(size).map(|block| decibels(mean_square(block))).collect()
}
/// 0 for no values at all.
pub fn percentile(values: &[f64], share: f64) -> f64 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let at = sorted.len().saturating_sub(1) as f64 * share;
    let Some(&low) = sorted.get(at as usize) else { return 0.0 };
    low + (sorted[at.ceil() as usize] - low) * at.fract()
}
/// Samples between two times, as far as there are any.
pub(crate) fn between(sound: &[f32], from: f64, to: f64) -> &[f32] {
    let at = |time: f64| ((time * HZ).round().max(0.0) as usize).min(sound.len());
    &sound[at(from)..at(to).max(at(from))]
}

/// In-place radix-2 FFT; the length must be a power of two.
pub(crate) fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    assert!(n.is_power_of_two() && im.len() == n);
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let turns: Vec<(f64, f64)> = (0..n / 2).map(|i| (2.0 * PI * i as f64 / n as f64).sin_cos()).map(|(s, c)| (c, -s)).collect();
    let mut size = 2;
    while size <= n {
        let half = size / 2;
        for start in (0..n).step_by(size) {
            for i in 0..half {
                let (a, b) = (start + i, start + i + half);
                let (c, s) = turns[i * (n / size)];
                let (x, y) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - x, im[a] - y);
                re[a] += x;
                im[a] += y;
            }
        }
        size *= 2;
    }
}

/// The quietest moment around a time, in seconds: where one word ends and the next begins.
pub fn quietest(sound: &[f32], around: f64, reach: f64) -> f64 {
    const BLOCK: usize = RATE as usize / 200;
    let block_at = |time: f64| (time * HZ / BLOCK as f64).round().max(0.0) as usize;
    let count = sound.len() / BLOCK;
    let (from, to) = (block_at(around - reach).min(count), block_at(around + reach).min(count));
    let power = |i: usize| mean_square(&sound[(i.max(1) - 1) * BLOCK..((i + 2) * BLOCK).min(sound.len())]);
    let best = (from..to).min_by(|&a, &b| power(a).total_cmp(&power(b))).unwrap_or(from);
    ((best as f64 + 0.5) * BLOCK as f64 / HZ).min(seconds(sound))
}

/// How abruptly a sound begins, from 0 to 1: speech starts from silence, and a loud first moment means that its first letter is cut into.
pub fn abruptness(sound: &[f32]) -> f64 {
    let level = levels(sound, RATE as usize / 100);
    level.first().map_or(0.0, |first| ((25.0 - (percentile(&level, 0.95) - first)) / 20.0).clamp(0.0, 1.0))
}

/// Another sampling rate, by a windowed sinc; nothing above the lower of the two is let through.
pub fn check_rate(rate: u32) -> Result<(), String> {
    if (8_000..=192_000).contains(&rate) {
        Ok(())
    } else {
        Err(format!("{rate} is not a sampling rate from 8000 to 192000"))
    }
}

pub fn resample(sound: &[f32], from: u32, to: u32) -> Vec<f32> {
    const TAPS: i64 = 24;
    if from == to || sound.is_empty() {
        return sound.to_vec();
    }
    let step = f64::from(from) / f64::from(to);
    let cut = (1.0 / step).min(1.0) * 0.96;
    let reach = (TAPS as f64 / cut).ceil() as i64;
    (0..(sound.len() as f64 / step).floor() as i64)
        .map(|i| {
            let at = i as f64 * step;
            let middle = at.floor() as i64;
            let mut sum = 0.0;
            for k in middle - reach + 1..=middle + reach {
                let Some(&x) = usize::try_from(k).ok().and_then(|k| sound.get(k)) else { continue };
                let d = at - k as f64;
                let sinc = if d.abs() < 1e-9 { cut } else { (PI * d * cut).sin() / (PI * d) };
                sum += f64::from(x) * sinc * (0.5 + 0.5 * (PI * d / (reach as f64 + 1.0)).cos());
            }
            sum as f32
        })
        .collect()
}
