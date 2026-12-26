//! Reading and writing WAV files.

use super::{resample, RATE};

/// 16-bit mono at 24 kHz.
pub fn write(sound: &[f32]) -> Vec<u8> {
    let size = sound.len() as u32 * 2;
    let mut file = Vec::with_capacity(44 + size as usize);
    file.extend(b"RIFF");
    file.extend((36 + size).to_le_bytes());
    file.extend(b"WAVEfmt ");
    file.extend(16u32.to_le_bytes());
    file.extend([1u16, 1].iter().flat_map(|x| x.to_le_bytes()));
    file.extend([RATE, RATE * 2].iter().flat_map(|x| x.to_le_bytes()));
    file.extend([2u16, 16].iter().flat_map(|x| x.to_le_bytes()));
    file.extend(b"data");
    file.extend(size.to_le_bytes());
    file.extend(sound.iter().flat_map(|x| ((x.clamp(-1.0, 1.0) * 32767.0).round() as i16).to_le_bytes()));
    file
}

/// Any PCM or float WAV as mono at 24 kHz.
pub fn read(file: &[u8]) -> Result<Vec<f32>, String> {
    let bad = || "This is not a WAV file that can be read".to_string();
    if file.get(..4) != Some(b"RIFF") || file.get(8..12) != Some(b"WAVE") {
        return Err(bad());
    }
    let u16_at = |at: usize| file.get(at..at + 2).map(|b| u16::from_le_bytes([b[0], b[1]]));
    let u32_at = |at: usize| file.get(at..at + 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
    let mut at = 12;
    let mut format = None;
    while let (Some(name), Some(size)) = (file.get(at..at + 4), u32_at(at + 4)) {
        let body = at + 8;
        if name == b"fmt " {
            let kind = u16_at(body).ok_or_else(bad)?;
            let kind = if kind == 0xfffe { u16_at(body + 24).ok_or_else(bad)? } else { kind };
            format = Some((
                kind,
                u16_at(body + 2).ok_or_else(bad)?,
                u32_at(body + 4).ok_or_else(bad)?,
                u16_at(body + 14).ok_or_else(bad)?,
            ));
        } else if name == b"data" {
            let (kind, channels, rate, bits) = format.ok_or_else(bad)?;
            let bytes = usize::from(bits / 8);
            let data = &file[body..file.len().min(body.saturating_add(size as usize))];
            let one = |b: &[u8]| match (kind, bits) {
                (1, 8) => Some((f32::from(b[0]) - 128.0) / 128.0),
                (1, 16) => Some(f32::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0),
                (1, 24) => Some((i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0),
                (1, 32) => Some(i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0),
                (3, 32) => Some(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
                _ => None,
            };
            if bytes == 0 || channels == 0 || !(8_000..=192_000).contains(&rate) {
                return Err(bad());
            }
            let samples: Vec<f32> = data.chunks_exact(bytes).map(one).collect::<Option<_>>().ok_or_else(bad)?;
            let channels = usize::from(channels);
            let mono: Vec<f32> =
                samples.chunks_exact(channels).map(|frame| frame.iter().sum::<f32>() / channels as f32).collect();
            return Ok(resample(&mono, rate, RATE));
        }
        at = body.saturating_add(size as usize).saturating_add(size as usize % 2);
    }
    Err(bad())
}
