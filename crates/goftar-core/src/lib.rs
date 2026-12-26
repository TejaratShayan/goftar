//! Goftar without its models: what a text asks of a voice, and how a recorded or generated sound is made to follow it.
//!
//! * [`text`] writes a text the way a model can read it, and compares texts.
//! * [`prosody`] says where to rest and what to draw out, and places that on a sound.
//! * [`audio`] measures and changes sounds: 24 kHz, mono, in [-1, 1].
//! * [`speech`] makes takes with a [`speech::Speaker`], checks them with a [`speech::Listener`] and keeps the best.

pub mod audio;
pub mod prosody;
pub mod speech;
pub mod text;

use serde::{Deserialize, Serialize};

/// The languages whose texts Goftar has rules for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Fa,
    En,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Self::Fa => "fa",
            Self::En => "en",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Mood {
    #[default]
    Neutral,
    Happy,
    Excited,
    Angry,
    Afraid,
    Sad,
    Soft,
}

/// A word as a recogniser heard it, in seconds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HeardWord {
    pub text: String,
    pub start: f64,
    pub end: f64,
}
