//! TinyASR in a WebAssembly sandbox. Its code (GPL-3.0) is no part of Goftar: it is a file that is downloaded and run like a model.

use crate::models::listening_model;
use flate2::read::GzDecoder;
use goftar_core::{
    audio::{resample, RATE},
    HeardWord, Language,
};
use std::io::Read;
use std::path::Path;
use std::time::Instant;
use wasmtime::{Engine, Instance, Linker, Memory, Module, Store, TypedFunc, WasmParams, WasmResults};

const ERROR_SIZE: usize = 512;
const HEARS: u32 = 16_000;
const LEAD: f64 = 0.3; // seconds of silence that help it to catch the first word
const TAIL: f64 = 0.5;

pub struct TinyAsr {
    store: Store<()>,
    instance: Instance,
    memory: Memory,
    models: i32,
    language: &'static str,
}

type Failed = String;
fn told(error: impl std::fmt::Display) -> Failed {
    format!("TinyASR: {error}")
}

impl TinyAsr {
    pub fn load(folder: &Path, language: Language) -> Result<Self, Failed> {
        let unpacked = |name: &str| -> Result<Vec<u8>, Failed> {
            let packed = std::fs::File::open(folder.join(name)).map_err(told)?;
            let mut bytes = Vec::new();
            GzDecoder::new(packed).read_to_end(&mut bytes).map_err(told)?;
            Ok(bytes)
        };
        let engine = Engine::default();
        let module = Module::from_file(&engine, folder.join("tinyasr.wasm")).map_err(told)?;
        let mut linker = Linker::new(&engine);
        let start = Instant::now();
        linker.func_wrap("env", "now", move || start.elapsed().as_secs_f64()).map_err(told)?;
        let mut store = Store::new(&engine, ());
        let instance = linker.instantiate(&mut store, &module).map_err(told)?;
        let memory = instance.get_memory(&mut store, "memory").ok_or("TinyASR has no memory")?;
        let mut asr = Self { store, instance, memory, models: 0, language: language.code() };
        let (model, voice_activity) = (unpacked(listening_model(language))?, unpacked("silero_vad.onnx.gz")?);
        let (m, v) = (asr.lend(&model)?, asr.lend(&voice_activity)?);
        asr.models = asr.checked(|asr, error| {
            asr.call("tinyasr_load", (m, model.len() as i32, v, voice_activity.len() as i32, error, ERROR_SIZE as i32))
        })?;
        asr.give_back(m, model.len())?;
        asr.give_back(v, voice_activity.len())?;
        Ok(asr)
    }

    fn call<P: WasmParams, R: WasmResults>(&mut self, name: &str, with: P) -> Result<R, Failed> {
        let function: TypedFunc<P, R> = self.instance.get_typed_func(&mut self.store, name).map_err(told)?;
        function.call(&mut self.store, with).map_err(told)
    }
    fn lend(&mut self, bytes: &[u8]) -> Result<i32, Failed> {
        let pointer: i32 = self.call("tinyasr_alloc", bytes.len() as i32)?;
        self.memory.write(&mut self.store, pointer as u32 as usize, bytes).map_err(told)?;
        Ok(pointer)
    }
    fn give_back(&mut self, pointer: i32, size: usize) -> Result<(), Failed> {
        self.call("tinyasr_dealloc", (pointer, size as i32))
    }
    fn text_at(&self, pointer: i32) -> String {
        let bytes = self.memory.data(&self.store).get(pointer as u32 as usize..).unwrap_or_default();
        String::from_utf8_lossy(bytes.split(|&byte| byte == 0).next().unwrap_or_default()).into_owned()
    }
    /// Runs a constructor that returns null and a message when it fails.
    fn checked(&mut self, make: impl FnOnce(&mut Self, i32) -> Result<i32, Failed>) -> Result<i32, Failed> {
        let error = self.lend(&[0; ERROR_SIZE])?;
        let made = make(self, error)?;
        let message = self.text_at(error);
        self.give_back(error, ERROR_SIZE)?;
        if made == 0 {
            Err(told(message))
        } else {
            Ok(made)
        }
    }

    /// The words of a sound of 24 kHz, and when each is said.
    pub fn words(&mut self, sound: &[f32]) -> Result<Vec<HeardWord>, Failed> {
        let quiet = |seconds: f64| std::iter::repeat_n(0.0, (seconds * f64::from(HEARS)) as usize);
        let pcm: Vec<u8> =
            quiet(LEAD).chain(resample(sound, RATE, HEARS)).chain(quiet(TAIL)).flat_map(|x: f32| x.to_le_bytes()).collect();
        let language = format!("{}\0", self.language);
        let code = self.lend(language.as_bytes())?;
        let models = self.models;
        let file = self.checked(|asr, error| asr.call("tinyasr_file_new", (models, code, 0, error, ERROR_SIZE as i32)));
        self.give_back(code, language.len())?;
        let file = file?;
        let heard = self.transcribe(file, &pcm);
        self.call::<_, ()>("tinyasr_file_free", file)?;
        let end = goftar_core::audio::seconds(sound);
        Ok(heard?
            .into_iter()
            .map(|word| HeardWord {
                text: word.text.trim().into(),
                start: (word.start - LEAD).clamp(0.0, end),
                end: (word.end - LEAD).clamp(0.0, end),
            })
            .collect())
    }

    fn transcribe(&mut self, file: i32, pcm: &[u8]) -> Result<Vec<HeardWord>, Failed> {
        let samples = self.lend(pcm)?;
        self.call::<_, ()>("tinyasr_file_push", (file, samples, (pcm.len() / 4) as i32))?;
        self.give_back(samples, pcm.len())?;
        self.call::<_, ()>("tinyasr_file_finish", file)?;
        let mut words: Vec<HeardWord> = Vec::new();
        loop {
            let piece: i32 = self.call("tinyasr_file_next", file)?;
            if piece == 0 {
                return Ok(words);
            }
            words.extend(serde_json::from_str::<Vec<HeardWord>>(&self.text_at(piece)).map_err(told)?);
        }
    }
}
