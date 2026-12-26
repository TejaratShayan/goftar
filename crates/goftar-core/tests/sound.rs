use goftar_core::audio::acoustics::{hisses, measure, semitones};
use goftar_core::audio::intonation::intoned;
use goftar_core::audio::loudness::{lufs, mastered};
use goftar_core::audio::tempo::{stretch, Pace};
use goftar_core::audio::{resample, seconds, wav, RATE};
use std::f64::consts::TAU;

/// Something like a sung vowel.
fn voice(hertz: f64, length: f64) -> Vec<f32> {
    let wave = |time: f64| (1..=12).map(|n| (TAU * hertz * f64::from(n) * time).sin() / f64::from(n)).sum::<f64>() * 0.15;
    (0..(length * f64::from(RATE)) as usize).map(|i| wave(i as f64 / f64::from(RATE)) as f32).collect()
}
fn near(a: f64, b: f64, by: f64) {
    assert!((a - b).abs() <= by, "{a} is not within {by} of {b}");
}

#[test]
fn a_wav_file_gives_the_same_sound_back() {
    let sound = voice(150.0, 0.5);
    let back = wav::read(&wav::write(&sound)).unwrap();
    assert_eq!(back.len(), sound.len());
    assert!(back.iter().zip(&sound).all(|(a, b)| (a - b).abs() < 1e-3));
}

#[test]
fn what_is_no_wav_file_is_refused() {
    let file = wav::write(&voice(150.0, 0.1));
    for broken in [&b""[..], b"ID3 something", &file[..20], &file[..40]] {
        assert!(wav::read(broken).is_err());
    }
}

#[test]
fn another_rate_keeps_the_length() {
    near(resample(&voice(150.0, 1.0), RATE, 16_000).len() as f64, 16_000.0, 2.0);
}

#[test]
fn slower_is_longer_and_keeps_the_pitch() {
    let sound = voice(150.0, 1.5);
    let slow = stretch(&sound, &[], 0.75).sound;
    near(seconds(&slow), 2.0, 0.05);
    near(measure(&slow).pitch.unwrap(), semitones(150.0), 0.3);
}

#[test]
fn only_the_part_that_is_drawn_out_gets_longer() {
    let sound = voice(150.0, 2.0);
    let drawn = stretch(&sound, &[Pace { from: 0.5, to: 1.0, by: 2.0, ending: false }], 1.0);
    near(seconds(&drawn.sound), 2.5, 0.06);
    near(drawn.heard_at(0.4), 0.4, 0.05);
    near(drawn.source_at(drawn.heard_at(1.5)), 1.5, 0.02);
}

#[test]
fn another_pitch_keeps_the_length() {
    let sound = voice(150.0, 1.5);
    let higher = intoned(&sound, 3.0);
    assert_eq!(higher.len(), sound.len());
    near(measure(&higher).pitch.unwrap() - measure(&sound).pitch.unwrap(), 3.0, 0.5);
}

#[test]
fn the_level_is_met_without_clipping() {
    let loud = mastered(&voice(150.0, 2.0), -18.0);
    near(lufs(&loud).unwrap(), -18.0, 0.5);
    assert!(loud.iter().all(|x| x.abs() <= 1.0));
    assert!(lufs(&vec![0.0; RATE as usize]).is_none());
}

#[test]
fn noise_hisses_and_a_voice_does_not() {
    let mut seed = 1u32;
    let mut noise = || {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (f64::from(seed) / f64::from(u32::MAX) - 0.5) as f32
    };
    assert!(hisses(&(0..RATE * 2).map(|_| noise()).collect::<Vec<_>>()));
    // Four syllables a second.
    let syllable = |i: usize| (TAU * 2.0 * i as f64 / f64::from(RATE)).sin().abs() as f32;
    assert!(!hisses(&voice(150.0, 2.0).iter().enumerate().map(|(i, x)| x * syllable(i)).collect::<Vec<_>>()));
}
