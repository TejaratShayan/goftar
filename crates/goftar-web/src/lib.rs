//! What a browser needs of Goftar. The graphics card answers later, so the page goes through the takes of a text by hand.
#![cfg(target_arch = "wasm32")]

use goftar::core::speech::{follow, Report, Spoken as Said, Takes};
use goftar::core::{audio, HeardWord, Language};
use goftar::{models, pokka, Say};
use pokka_core::{mimi::MimiEncoder, safetensors::SafeTensors, PokkaFrontend, PokkaModel, WgpuEngine};
use wasm_bindgen::prelude::*;

const GPU_TOKENS: usize = 1024;

fn told(message: impl ToString) -> JsValue {
    JsError::new(&message.to_string()).into()
}

fn language(code: &str) -> Result<Language, JsValue> {
    serde_json::from_value(code.into()).map_err(told)
}

/// The files for a language as JSON: `[{name, url, size, sha256}]`.
#[wasm_bindgen]
pub fn files(kind: &str, code: &str) -> Result<String, JsValue> {
    let files = match kind {
        "speaking" => models::speaking(),
        "listening" => models::listening(language(code)?),
        "voice" => vec![models::preset(code).ok_or_else(|| told(no_voice(code)))?],
        _ => return Err(told("no such files")),
    };
    serde_json::to_string(&files).map_err(told)
}
fn no_voice(name: &str) -> String {
    let names: Vec<_> = models::preset_names().collect();
    format!("There is no voice \"{name}\". Add it first, or use one of: {}", names.join(", "))
}
#[wasm_bindgen]
pub fn preset_names() -> Vec<String> {
    models::preset_names().map(String::from).collect()
}
#[wasm_bindgen]
pub fn default_voice(code: &str) -> Result<String, JsValue> {
    Ok(models::default_voice(language(code)?).into())
}
/// Reads a file of a ready voice.
#[wasm_bindgen]
pub fn read_voice(file: &[u8]) -> Result<Vec<f32>, JsValue> {
    Ok(SafeTensors::parse(file).and_then(|file| file.load_f32("voice_latents")).map_err(told)?.1)
}
#[wasm_bindgen]
pub fn read_wav(file: &[u8]) -> Result<Vec<f32>, JsValue> {
    audio::wav::read(file).map_err(told)
}
#[wasm_bindgen]
pub fn resample(sound: &[f32], from: u32, to: u32) -> Result<Vec<f32>, JsValue> {
    audio::check_rate(from).map_err(told)?;
    Ok(audio::resample(sound, from, to))
}

#[wasm_bindgen]
pub struct Speaker {
    model: PokkaModel,
    encoder: MimiEncoder,
    frontend: PokkaFrontend,
    gpu: Option<WgpuEngine>,
}

#[wasm_bindgen]
impl Speaker {
    #[wasm_bindgen(constructor)]
    pub fn new(config: &str, weights: &[u8], tokenizer: &str) -> Result<Speaker, JsValue> {
        Ok(Speaker {
            encoder: MimiEncoder::from_bytes(weights).map_err(told)?,
            model: PokkaModel::from_bytes(config, weights, true).map_err(told)?,
            frontend: PokkaFrontend::from_tokenizer_json(tokenizer).map_err(told)?,
            gpu: None,
        })
    }

    /// Moves the work to the graphics card.
    pub async fn use_gpu(&mut self) -> Result<(), JsValue> {
        self.gpu = Some(WgpuEngine::new_async(&self.model, GPU_TOKENS).await.map_err(told)?);
        Ok(())
    }

    /// The voice of a recording, to give to `speak`.
    pub fn voice_of(&self, recording: &[f32], rate: u32) -> Result<Vec<f32>, JsValue> {
        pokka::clip_of(recording, rate).and_then(|clip| self.encoder.encode(&clip)).map_err(told)
    }

    pub async fn speak(&self, text: String, voice: Vec<f32>, code: String, seed: f64) -> Result<Vec<f32>, JsValue> {
        let frames = voice.len() / pokka::LATENT_SIZE;
        let mut sound = Vec::new();
        for pokka::Piece { tokens, params } in pokka::pieces(&self.model, &self.frontend, &text, language(&code)?, seed as u64) {
            let piece = match &self.gpu {
                Some(gpu) => {
                    let mut piece = Vec::new();
                    let add = |part: &[f32]| piece.extend_from_slice(part);
                    gpu.stream_tokens_async(&self.model, &tokens, &voice, frames, &params, None, add).await.map_err(told)?;
                    piece
                }
                None => self.model.synthesize_tokens(&tokens, &voice, frames, &params, None).0,
            };
            pokka::append(&mut sound, &piece);
        }
        Ok(sound)
    }

    /// Gives `each` what was made while the model goes on; it returns false to stop.
    pub async fn speak_live(
        &self,
        text: String,
        voice: Vec<f32>,
        code: String,
        seed: f64,
        each: js_sys::Function,
    ) -> Result<(), JsValue> {
        let mut hear = |sound: Vec<f32>| {
            each.call1(&JsValue::NULL, &js_sys::Float32Array::from(&sound[..])).is_ok_and(|goes_on| goes_on.is_truthy())
        };
        let language = language(&code)?;
        let Some(gpu) = &self.gpu else {
            pokka::speak_live((&self.model, &self.frontend), &voice, &text, language, seed as u64, &mut hear);
            return Ok(());
        };
        let frames = voice.len() / pokka::LATENT_SIZE;
        let pieces = pokka::pieces(&self.model, &self.frontend, &text, language, seed as u64);
        for (index, pokka::Piece { tokens, params }) in pieces.into_iter().enumerate() {
            let mut live = pokka::Live::new(index, &mut hear);
            // Pokka cannot be stopped inside of a piece on the graphics card, so what comes after a stop is dropped.
            let add = |part: &[f32]| _ = live.hear(part);
            gpu.stream_tokens_async(&self.model, &tokens, &voice, frames, &params, None, add).await.map_err(told)?;
            if !live.finish() {
                break;
            }
        }
        Ok(())
    }
}

fn asked(request: &str) -> Result<Say, JsValue> {
    serde_json::from_str(request).map_err(|error| told(format!("The request is not understood: {error}")))
}
fn words(heard: &str) -> Result<Vec<HeardWord>, JsValue> {
    serde_json::from_str(heard).map_err(told)
}

/// One text and its takes.
#[wasm_bindgen]
pub struct Task {
    takes: Takes,
    say: Say,
}
#[wasm_bindgen]
impl Task {
    #[wasm_bindgen(constructor)]
    pub fn new(request: &str) -> Result<Task, JsValue> {
        let say = asked(request)?;
        Ok(Task { takes: Takes::new(&say.text, say.wishes.clone()).map_err(told)?, say })
    }
    /// A text sentence by sentence, for a stream.
    pub fn parts(request: &str) -> Result<Vec<Task>, JsValue> {
        let say = asked(request)?;
        let parts = Takes::parts(&say.text, &say.wishes).map_err(told)?;
        if !say.check {
            say.wishes.check_live().map_err(told)?;
        }
        Ok(parts.into_iter().map(|takes| Task { takes, say: say.clone() }).collect())
    }
    /// The silence behind it.
    pub fn rest(&self) -> Vec<f32> {
        self.takes.rest()
    }
    /// What is known of a piece that nobody checked.
    pub fn live_json(&self) -> String {
        let said = Said { sound: Vec::new(), words: Vec::new(), report: Report::live(self.say.wishes.seed) };
        Spoken(said).json()
    }
    pub fn language(&self) -> String {
        self.say.wishes.language.code().into()
    }
    pub fn voice(&self) -> String {
        self.say.voice.clone().unwrap_or_else(|| models::default_voice(self.say.wishes.language).into())
    }
    pub fn mood(&self) -> String {
        serde_json::to_value(self.say.wishes.mood).ok().and_then(|mood| mood.as_str().map(String::from)).unwrap_or_default()
    }
    pub fn check(&self) -> bool {
        self.say.check
    }
    pub fn for_model(&self) -> String {
        self.takes.for_model().into()
    }
    pub fn next_seed(&self) -> Option<f64> {
        self.takes.next_seed().map(|seed| seed as f64)
    }
    /// `heard` is the JSON of the words, or nothing without a recogniser.
    pub fn add(&mut self, seed: f64, sound: Vec<f32>, heard: Option<String>) -> Result<(), JsValue> {
        self.takes.add(seed as u64, sound, heard.map(|heard| words(&heard)).transpose()?);
        Ok(())
    }
    pub fn finish(self) -> Result<Spoken, JsValue> {
        self.takes.finish().map(Spoken).map_err(told)
    }
}

#[wasm_bindgen]
pub fn follow_text(request: &str, sound: Vec<f32>, heard: &str) -> Result<Spoken, JsValue> {
    let say = asked(request)?;
    follow(&say.text, &say.wishes, sound, words(heard)?).map(Spoken).map_err(told)
}

#[wasm_bindgen]
pub struct Spoken(Said);
#[wasm_bindgen]
impl Spoken {
    pub fn sound(&self) -> Vec<f32> {
        self.0.sound.clone()
    }
    /// `{words, report}`
    pub fn json(&self) -> String {
        serde_json::json!({ "words": self.0.words, "report": self.0.report }).to_string()
    }
}
