//! Goftar with its models: Pokka speaks, TinyASR listens. For other languages there is a C interface, see `include/goftar.h`.

pub mod models;
pub mod pokka;
mod request;

#[cfg(not(target_arch = "wasm32"))]
mod capi;
#[cfg(not(target_arch = "wasm32"))]
mod download;
#[cfg(not(target_arch = "wasm32"))]
mod engine;
#[cfg(not(target_arch = "wasm32"))]
mod tinyasr;

#[cfg(not(target_arch = "wasm32"))]
pub use engine::{Goftar, Options, Voice};
pub use goftar_core as core;
pub use request::Say;
