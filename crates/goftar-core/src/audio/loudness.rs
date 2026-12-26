//! Loudness as ears take it, by ITU-R BS.1770: in LUFS, for a mono sound that comes from both speakers.

use super::HZ;
use std::f64::consts::PI;

/// The two filters of BS.1770, for this rate: b0, b1, b2, a1, a2.
fn weighting() -> [[f64; 5]; 2] {
    let shelf = (PI * 1681.974450955533 / HZ).tan();
    let (q, high) = (0.7071752369554196, 10f64.powf(3.999843853973347 / 20.0));
    let band = high.powf(0.4996667741545416);
    let a0 = 1.0 + shelf / q + shelf * shelf;
    let pass = (PI * 38.13547087602444 / HZ).tan();
    let p0 = 1.0 + pass / 0.5003270373238773 + pass * pass;
    [
        [
            (high + band * shelf / q + shelf * shelf) / a0,
            2.0 * (shelf * shelf - high) / a0,
            (high - band * shelf / q + shelf * shelf) / a0,
            2.0 * (shelf * shelf - 1.0) / a0,
            (1.0 - shelf / q + shelf * shelf) / a0,
        ],
        [1.0, -2.0, 1.0, 2.0 * (pass * pass - 1.0) / p0, (1.0 - pass / 0.5003270373238773 + pass * pass) / p0],
    ]
}

/// How loud the whole is; silences do not count. Nothing when nothing is heard. A sound shorter than 0.4 s counts as one block.
pub fn lufs(sound: &[f32]) -> Option<f64> {
    let loudness_of = |power: f64| -0.691 + 10.0 * 2f64.log10() + 10.0 * (power + 1e-12).log10();
    let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len().max(1) as f64;
    let mut state = [[0.0; 4]; 2];
    let filters = weighting();
    let squares: Vec<f64> = sound
        .iter()
        .map(|&x| {
            let y = filters.iter().zip(&mut state).fold(f64::from(x), |x, ([b0, b1, b2, a1, a2], [x1, x2, y1, y2])| {
                let y = b0 * x + b1 * *x1 + b2 * *x2 - a1 * *y1 - a2 * *y2;
                (*x2, *x1, *y2, *y1) = (*x1, x, *y1, y);
                y
            });
            y * y
        })
        .collect();
    let step = (0.1 * HZ) as usize;
    let steps: Vec<f64> = squares.chunks(step).filter(|part| part.len() == step || squares.len() < step).map(mean).collect();
    let heard: Vec<f64> = steps.windows(steps.len().clamp(1, 4)).map(mean).filter(|&power| loudness_of(power) > -70.0).collect();
    if heard.is_empty() {
        return None;
    }
    let least = loudness_of(mean(&heard)) - 10.0;
    let rest: Vec<f64> = heard.into_iter().filter(|&power| loudness_of(power) > least).collect();
    Some(loudness_of(mean(&rest)))
}

/// Holds the peaks under a level, turning down only the moments around them.
pub fn limited(sound: &[f32], decibels: f64) -> Vec<f32> {
    const SLICE: usize = 24; // samples; 1 ms
    const REACH: usize = 8; // slices on each side in which the gain goes down before a peak and up after it
    let ceiling = 10f32.powf(decibels as f32 / 20.0);
    let wanted: Vec<f32> =
        sound.chunks(SLICE).map(|slice| (ceiling / slice.iter().fold(ceiling, |top, x| top.max(x.abs()))).min(1.0)).collect();
    if wanted.iter().all(|&gain| gain == 1.0) {
        return sound.to_vec();
    }
    let around =
        |values: &[f32], i: usize, reach: usize| values[i.saturating_sub(reach)..(i + reach + 1).min(values.len())].to_vec();
    let least: Vec<f32> = (0..wanted.len()).map(|i| around(&wanted, i, REACH).into_iter().fold(1.0, f32::min)).collect();
    let smooth: Vec<f32> = (0..least.len())
        .map(|i| {
            let near = around(&least, i, REACH - 1);
            near.iter().sum::<f32>() / near.len() as f32
        })
        .collect();
    sound
        .iter()
        .enumerate()
        .map(|(i, x)| {
            let place = (i as f32 / SLICE as f32 - 0.5).max(0.0);
            let now = smooth[place as usize];
            x * (now + (smooth.get(place as usize + 1).copied().unwrap_or(now) - now) * place.fract())
        })
        .collect()
}

/// Brings the whole to a loudness, and its peaks under -1.5 dB.
pub fn mastered(sound: &[f32], target: f64) -> Vec<f32> {
    let Some(now) = lufs(sound) else { return sound.to_vec() };
    let gain = 10f64.powf((target - now) / 20.0) as f32;
    limited(&sound.iter().map(|x| x * gain).collect::<Vec<_>>(), -1.5)
}
