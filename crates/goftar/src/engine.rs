use crate::{download::download, models, pokka, tinyasr::TinyAsr, Say};
use goftar_core::{
    audio::{resample, RATE},
    speech::{self, Listener, Report, Speaker, Spoken, Takes},
    HeardWord, Language, Mood,
};
use pokka_core::{mimi::MimiEncoder, PokkaFrontend, PokkaModel};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Options {
    /// The folder of the models; `~/.goftar/models` by default.
    pub models: Option<PathBuf>,
    /// Never use the internet: a file that is missing is an error.
    pub offline: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct Voice {
    pub name: String,
    /// The moods for which it has a clip of its own.
    pub moods: Vec<Mood>,
    pub added: bool,
}

struct Pokka {
    model: PokkaModel,
    frontend: PokkaFrontend,
    encoder: MimiEncoder,
}

/// The models, loaded when they are first needed. It may be shared between threads; one sentence is made at a time, on all processors.
pub struct Goftar {
    folder: PathBuf,
    offline: bool,
    pokka: OnceLock<Pokka>,
    /// One recogniser for each language.
    listeners: Mutex<HashMap<Language, TinyAsr>>,
    voices: RwLock<HashMap<(String, Mood), Arc<Vec<f32>>>>,
    /// Held while a model works or is loaded.
    busy: Mutex<()>,
}

impl Goftar {
    /// Loads nothing yet.
    pub fn new(options: Options) -> Self {
        Self {
            folder: options.models.unwrap_or_else(crate::download::default_folder),
            offline: options.offline,
            pokka: OnceLock::new(),
            listeners: Mutex::default(),
            voices: RwLock::default(),
            busy: Mutex::default(),
        }
    }

    /// Gets the files for these languages now, about 530 MB for one. Whatever is needed is also downloaded by itself at its first use.
    pub fn download(&self, languages: &[Language], report: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), String> {
        let mut files = models::speaking();
        for &language in languages {
            files.extend(models::listening(language).into_iter().chain(models::preset(models::default_voice(language))));
        }
        files.sort_by(|a, b| a.name.cmp(&b.name));
        files.dedup_by(|a, b| a.name == b.name);
        self.need(&files, report)
    }

    fn need(&self, files: &[models::Asset], report: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), String> {
        if self.offline {
            return match files.iter().find(|file| !self.folder.join(&file.name).exists()) {
                Some(file) => Err(format!("{} is missing in {}", file.name, self.folder.display())),
                None => Ok(()),
            };
        }
        download(&self.folder, files, report)
    }

    fn pokka(&self) -> Result<&Pokka, String> {
        if let Some(pokka) = self.pokka.get() {
            return Ok(pokka);
        }
        self.need(&models::speaking(), &mut |_, _| true)?;
        let folder = self.folder.join("pokka");
        let loaded = Pokka {
            model: PokkaModel::from_dir(&folder, true)?,
            frontend: PokkaFrontend::from_bundle_dir(&folder)?,
            encoder: MimiEncoder::from_file(folder.join("model.safetensors"))?,
        };
        Ok(self.pokka.get_or_init(|| loaded))
    }

    fn listen(&self, sound: &[f32], language: Language) -> Result<Vec<HeardWord>, String> {
        let mut listeners = self.listeners.lock().unwrap_or_else(|broken| broken.into_inner());
        if !listeners.contains_key(&language) {
            self.need(&models::listening(language), &mut |_, _| true)?;
            listeners.insert(language, TinyAsr::load(&self.folder.join("tinyasr"), language)?);
        }
        let heard = listeners.get_mut(&language).map(|asr| asr.words(sound));
        // After a trap the memory of the recogniser cannot be trusted, so the next call loads it again.
        if matches!(heard, Some(Err(_))) {
            listeners.remove(&language);
        }
        heard.unwrap_or_else(|| Err("The recogniser is not loaded".into()))
    }

    fn work(&self) -> std::sync::MutexGuard<'_, ()> {
        self.busy.lock().unwrap_or_else(|broken| broken.into_inner())
    }

    /// Makes a voice of a recording: 3 to 5 seconds of one person, close to the microphone, without music. A voice may have a clip for each
    /// mood; the neutral one stands in for those that are missing. Ask people before you copy their voice.
    pub fn add_voice(&self, name: &str, mood: Mood, clip: &[f32], rate: u32) -> Result<(), String> {
        if name.trim().is_empty() {
            return Err("A voice needs a name".into());
        }
        let part = pokka::clip_of(clip, rate)?;
        let _work = self.work();
        let latents = self.pokka()?.encoder.encode(&part)?;
        self.keep(name, mood, latents);
        Ok(())
    }

    fn keep(&self, name: &str, mood: Mood, latents: Vec<f32>) -> Arc<Vec<f32>> {
        let latents = Arc::new(latents);
        self.voices.write().unwrap_or_else(|broken| broken.into_inner()).insert((name.into(), mood), latents.clone());
        latents
    }

    pub fn remove_voice(&self, name: &str) {
        self.voices.write().unwrap_or_else(|broken| broken.into_inner()).retain(|(known, _), _| known != name);
    }

    pub fn voices(&self) -> Vec<Voice> {
        let known = self.voices.read().unwrap_or_else(|broken| broken.into_inner());
        let presets = models::preset_names().map(String::from);
        let mut names: Vec<String> = known.keys().map(|(name, _)| name.clone()).chain(presets).collect();
        names.sort();
        names.dedup();
        let is_preset = |name: &str| models::preset(name).is_some();
        names
            .into_iter()
            .map(|name| Voice {
                moods: known.keys().filter(|(known, _)| *known == name).map(|(_, mood)| *mood).collect(),
                added: !is_preset(&name),
                name,
            })
            .collect()
    }

    fn voice(&self, name: &str, mood: Mood, pokka: &Pokka) -> Result<Arc<Vec<f32>>, String> {
        {
            let known = self.voices.read().unwrap_or_else(|broken| broken.into_inner());
            if let Some(voice) = known.get(&(name.into(), mood)).or_else(|| known.get(&(name.into(), Mood::Neutral))) {
                return Ok(voice.clone());
            }
        }
        let Some(preset) = models::preset(name) else {
            return Err(format!(
                "There is no voice \"{name}\". Add it first, or use one of: {}",
                models::preset_names().collect::<Vec<_>>().join(", ")
            ));
        };
        if let Some((_, latents)) = pokka.model.preset_voices.get(name) {
            return Ok(self.keep(name, Mood::Neutral, latents.clone()));
        }
        let file = self.folder.join(&preset.name);
        self.need(&[preset], &mut |_, _| true)?;
        let bytes = std::fs::read(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        let (_, latents) = pokka_core::safetensors::SafeTensors::parse(&bytes)?.load_f32("voice_latents")?;
        Ok(self.keep(name, Mood::Neutral, latents))
    }

    pub fn say(&self, say: &Say) -> Result<Spoken, String> {
        let language = say.wishes.language;
        // Mistakes in the text are told before anything is loaded.
        speech::prepare(&say.text, &say.wishes)?;
        let _work = self.work();
        let pokka = self.pokka()?;
        let voice = self.voice(say.voice.as_deref().unwrap_or(models::default_voice(language)), say.wishes.mood, pokka)?;
        let speaker = PokkaSpeaker { pokka, voice: &voice, language };
        let listener = Ears { goftar: self, language };
        speech::say(&say.text, &say.wishes, &speaker, say.check.then_some(&listener as &dyn Listener))
    }

    /// Says a text part by part, so that it can be played while the rest is being made; `each` returns false to stop.
    ///
    /// A part is a sentence that was checked and shaped as [`Goftar::say`] does it. Without `check` the parts are what the model has just
    /// made, a fraction of a second each and in one take; Goftar may not be called from `each` then.
    pub fn stream(&self, say: &Say, each: &mut dyn FnMut(Spoken) -> bool) -> Result<(), String> {
        let language = say.wishes.language;
        let parts = Takes::parts(&say.text, &say.wishes)?;
        if !say.check {
            say.wishes.check_live()?;
        }
        let (pokka, voice) = {
            let _work = self.work();
            let pokka = self.pokka()?;
            (pokka, self.voice(say.voice.as_deref().unwrap_or(models::default_voice(language)), say.wishes.mood, pokka)?)
        };
        let speaker = PokkaSpeaker { pokka, voice: &voice, language };
        let listener = Ears { goftar: self, language };
        for takes in parts {
            let goes_on = if say.check {
                let work = self.work();
                let spoken = takes.run(&speaker, Some(&listener))?;
                drop(work);
                each(spoken)
            } else {
                let _work = self.work();
                let seed = say.wishes.seed;
                let mut tell =
                    |sound: Vec<f32>| sound.is_empty() || each(Spoken { sound, words: Vec::new(), report: Report::live(seed) });
                pokka::speak_live((&pokka.model, &pokka.frontend), &voice, takes.for_model(), language, seed, &mut tell)
                    && tell(takes.rest())
            };
            if !goes_on {
                break;
            }
        }
        Ok(())
    }

    /// The words of a recording and when each is said. Long recordings are fine.
    pub fn transcribe(&self, sound: &[f32], rate: u32, language: Language) -> Result<Vec<HeardWord>, String> {
        goftar_core::audio::check_rate(rate)?;
        let _work = self.work();
        self.listen(&resample(sound, rate, RATE), language)
    }

    /// Makes a recording, or the sound of another speech model, follow its text: rests, drawn-out words, tags, pitch and level.
    pub fn follow(&self, say: &Say, sound: &[f32], rate: u32) -> Result<Spoken, String> {
        let heard = self.transcribe(sound, rate, say.wishes.language)?;
        speech::follow(&say.text, &say.wishes, resample(sound, rate, RATE), heard)
    }
}

struct PokkaSpeaker<'a> {
    pokka: &'a Pokka,
    voice: &'a [f32],
    language: Language,
}
impl Speaker for PokkaSpeaker<'_> {
    fn speak(&self, text: &str, seed: u64) -> Result<Vec<f32>, String> {
        Ok(pokka::speak(&self.pokka.model, &self.pokka.frontend, self.voice, text, self.language, seed))
    }
}
struct Ears<'a> {
    goftar: &'a Goftar,
    language: Language,
}
impl Listener for Ears<'_> {
    fn words(&self, sound: &[f32]) -> Result<Vec<HeardWord>, String> {
        self.goftar.listen(sound, self.language)
    }
}
