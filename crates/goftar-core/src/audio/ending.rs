use super::{acoustics::tone_colour, between, levels, HZ, RATE};

const BLOCK: usize = RATE as usize / 200;
const BACK: f64 = 0.35; // seconds before the end of a word in which its last vowel is
const BEYOND: f64 = 0.1; // seconds after it that are heard too, to know what vowel it was cut off in
const QUIETER: f64 = 9.0; // dB under the loudest of the vowels: a consonant
const SHORTEST: usize = 6; // blocks
const LONGEST: f64 = 0.09; // seconds; a «ـِ» after another vowel starts somewhere inside of one long sound
/// dB by which «ِ» is brighter than «ا», «و» and «ُ»; about 20 in the voices of a story.
const BRIGHTER: f64 = 10.0;

/// How much stronger a vowel is around 2200 Hz than around 1150 Hz.
fn brightness(vowel: &[f32]) -> f64 {
    let mut padded = vec![0.0; vowel.len().max(RATE as usize / 5)];
    let start = (padded.len() - vowel.len()) / 2;
    padded[start..start + vowel.len()].copy_from_slice(vowel);
    let colour = tone_colour(&padded, &[1150.0, 2200.0]);
    colour[1] - colour[0]
}

/// The last vowel of a word that is said from `from` to `to`. A recogniser tells the end of a word up to 0.15 s too late, so that vowel can
/// be the first one of the next word: the one before it is taken when it is much brighter («رباتِ بامزه»).
pub fn ending_of(sound: &[f32], from: f64, to: f64) -> (f64, f64) {
    let start = from.max(to - BACK);
    let part = between(sound, start, to + BEYOND);
    let mut once = 0.0;
    let low: Vec<f32> = part
        .iter()
        .map(|x| {
            once += 0.2 * (x - once); // up to about 900 Hz
            once
        })
        .collect();
    let loudness = levels(&low, BLOCK);
    let top = loudness.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let mut vowels: Vec<(usize, usize)> = Vec::new();
    for (i, _) in loudness.iter().enumerate().filter(|(_, &db)| db >= top - QUIETER) {
        match vowels.last_mut() {
            Some(last) if last.1 == i => last.1 += 1,
            _ => vowels.push((i, i + 1)),
        }
    }
    let ends = ((to - start) * HZ / BLOCK as f64).round() as usize;
    let mut found = vowels.into_iter().rev().filter(|&(a, b)| b - a >= SHORTEST && a + 1 < ends);
    let Some(last) = found.next() else { return (from.max(to - LONGEST), to) };
    let bright = |(a, b): (usize, usize)| brightness(&part[a * BLOCK..b * BLOCK]);
    let (a, b) = found.next().filter(|&before| bright(before) > bright(last) + BRIGHTER).unwrap_or(last);
    let time = |block: usize| start + (block * BLOCK) as f64 / HZ;
    let end = time(b.min(ends));
    (time(a).max(end - LONGEST), end)
}
