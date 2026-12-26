//! Pokka 1.0 with phonemes between Persian words.

use goftar_core::{
    audio::{check_rate, levels, percentile, resample, seconds, RATE},
    text::phonemes::for_pokka,
    Language,
};
use pokka_core::{
    apply_edge_fade, chunking::default_max_tokens, trim_chunk_silence, GenParams, PokkaFrontend, PokkaModel, StreamSilenceTrimmer,
};

pub const LATENT_SIZE: usize = 32;
/// Seconds of a clip that make the voice; the model does not use more.
pub const CLIP: f64 = 5.0;

const TEMPERATURE: f32 = 0.25; // what listening tests settled on
const PAUSE: f64 = 0.11; // seconds between two pieces of a long text
const EDGE_FADE: usize = 120;
/// A mark that is always a token of its own. Behind it, the space at the start of a text is kept.
const MARK: &str = "،";
const SPACE: &str = "Ġ";

/// The part of a recording that makes a voice.
pub fn clip_of(recording: &[f32], rate: u32) -> Result<Vec<f32>, String> {
    check_rate(rate)?;
    let clip = resample(recording, rate, RATE);
    let from = speech_from(&clip);
    let part = &clip[from..clip.len().min(from + (CLIP * f64::from(RATE)) as usize)];
    if seconds(part) < 1.0 {
        return Err("The clip of a voice needs at least one second of speech, better 3 to 5".into());
    }
    Ok(part.to_vec())
}

/// Where the speech of a clip starts, in samples: silence before it would take the place of the voice.
fn speech_from(clip: &[f32]) -> usize {
    let block = RATE as usize / 100;
    let level = levels(clip, block);
    let loud = percentile(&level, 0.95) - 30.0;
    level.iter().position(|&db| db > loud).unwrap_or(0).saturating_sub(5) * block
}

/// One piece of a text, ready for the model.
pub struct Piece {
    pub tokens: Vec<u32>,
    pub params: GenParams,
}

/// Splits a text into pieces that the model can say in one go.
pub fn pieces(model: &PokkaModel, frontend: &PokkaFrontend, text: &str, language: Language, seed: u64) -> Vec<Piece> {
    let code = language.code();
    let defaults = &model.config.defaults;
    frontend
        .split_text_for_tts(&for_pokka(text), code, None, default_max_tokens(code))
        .iter()
        .enumerate()
        .map(|(index, (piece, _))| Piece {
            tokens: tokens(frontend, code, piece),
            params: GenParams {
                temp: TEMPERATURE,
                eos_threshold: defaults.eos_threshold,
                steps_after_eos: defaults.steps_after_eos,
                min_steps_before_eos: defaults.min_steps_before_eos,
                seed: seed.wrapping_mul(1000).wrapping_add(index as u64),
                ..GenParams::default()
            },
        })
        .collect()
}

/// Puts the sound of the next piece behind the others.
pub fn append(sound: &mut Vec<f32>, piece: &[f32]) {
    if !sound.is_empty() {
        sound.resize(sound.len() + (PAUSE * f64::from(RATE)) as usize, 0.0);
    }
    let mut spoken = trim_chunk_silence(piece);
    apply_edge_fade(&mut spoken, EDGE_FADE);
    sound.extend(spoken);
}

pub fn speak(model: &PokkaModel, frontend: &PokkaFrontend, voice: &[f32], text: &str, language: Language, seed: u64) -> Vec<f32> {
    let mut sound = Vec::new();
    for Piece { tokens, params } in pieces(model, frontend, text, language, seed) {
        append(&mut sound, &model.synthesize_tokens(&tokens, voice, voice.len() / LATENT_SIZE, &params, None).0);
    }
    sound
}

/// Says a text piece by piece while it is being made; `each` returns false to stop. The level is as the model makes it.
pub fn speak_live(
    (model, frontend): (&PokkaModel, &PokkaFrontend),
    voice: &[f32],
    text: &str,
    language: Language,
    seed: u64,
    each: &mut dyn FnMut(Vec<f32>) -> bool,
) -> bool {
    for (index, Piece { tokens, params }) in pieces(model, frontend, text, language, seed).into_iter().enumerate() {
        let mut live = Live::new(index, each);
        model.stream_until(&tokens, voice, voice.len() / LATENT_SIZE, &params, None, |part| live.hear(part));
        if !live.finish() {
            return false;
        }
    }
    true
}

/// One piece that goes out while it is made, without the silence at its ends.
pub struct Live<'a> {
    each: &'a mut dyn FnMut(Vec<f32>) -> bool,
    trimmer: StreamSilenceTrimmer,
    goes_on: bool,
}
impl<'a> Live<'a> {
    /// `index` is the place of the piece in its text.
    pub fn new(index: usize, each: &'a mut dyn FnMut(Vec<f32>) -> bool) -> Self {
        let goes_on = index == 0 || each(vec![0.0; (PAUSE * f64::from(RATE)) as usize]);
        Self { each, trimmer: StreamSilenceTrimmer::new(EDGE_FADE), goes_on }
    }
    /// Tells whether more is wanted.
    pub fn hear(&mut self, part: &[f32]) -> bool {
        self.goes_on = self.goes_on && self.trimmer.push(part).is_none_or(&mut *self.each);
        self.goes_on
    }
    pub fn finish(self) -> bool {
        self.goes_on && self.trimmer.finish().is_none_or(self.each)
    }
}

/// Pokka reads phoneme tokens (`<en:k>`, `<fr:e>`) in English and French texts only. Here they may stand between the words of any.
fn tokens(frontend: &PokkaFrontend, code: &str, text: &str) -> Vec<u32> {
    let mut tokens = Vec::new();
    // The frontend drops the spaces at both ends of a text. They tell where a word begins: without them a word in phonemes sticks to the
    // one before it, and the one after it falls apart into letters.
    let add_words = |tokens: &mut Vec<u32>, part: &str| {
        let words = part.trim();
        if !words.is_empty() || tokens.is_empty() {
            // Every call starts with the token of the language, which belongs only at the beginning.
            if part.starts_with(char::is_whitespace) && !tokens.is_empty() {
                tokens.extend(frontend.encode(code, &format!("{MARK} {words}"), None).iter().skip(2));
            } else {
                tokens.extend(frontend.encode(code, words, None).iter().skip(usize::from(!tokens.is_empty())));
            }
        }
        if part.ends_with(char::is_whitespace) {
            tokens.extend(frontend.tokenizer.token_to_id(SPACE));
        }
    };
    let mut rest = text;
    while let Some((start, end, id)) = first_phoneme(frontend, rest) {
        if start > 0 || tokens.is_empty() {
            add_words(&mut tokens, &rest[..start]);
        }
        tokens.push(id);
        rest = &rest[end..];
    }
    if tokens.is_empty() {
        return frontend.encode(code, text, None);
    }
    if !rest.is_empty() {
        add_words(&mut tokens, rest);
    }
    tokens
}

/// Where the first phoneme token of the text starts and ends, and its number.
fn first_phoneme(frontend: &PokkaFrontend, text: &str) -> Option<(usize, usize, u32)> {
    text.match_indices('<').find_map(|(start, _)| {
        let end = start + text[start..].find('>')? + 1;
        let token = &text[start..end];
        let is_phoneme = token.starts_with("<en:") || token.starts_with("<fr:");
        Some((start, end, frontend.tokenizer.token_to_id(token).filter(|_| is_phoneme)?))
    })
}
