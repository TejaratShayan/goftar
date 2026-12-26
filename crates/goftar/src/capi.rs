//! The C interface, on which the packages for Python, Node.js, Go and Dart stand. Requests and answers are JSON; sounds are floats.

use crate::{Goftar, Options, Say};
use goftar_core::{audio::wav, Language, Mood};
use serde::Deserialize;
use serde_json::{json, Value};
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::ptr::null_mut;

/// What a call gave back: a sound, the bytes of a file, a JSON text, or an error.
pub struct GoftarResult {
    sound: Vec<f32>,
    bytes: Vec<u8>,
    json: CString,
    error: Option<CString>,
}
type Answer = Result<(Vec<f32>, Value), String>;

fn c_string(text: String) -> CString {
    CString::new(text.replace('\0', " ")).unwrap_or_default()
}

/// Runs a call; nothing that goes wrong in it may cross the border to another language.
fn answer(call: impl FnOnce() -> Answer) -> *mut GoftarResult {
    let done = catch_unwind(AssertUnwindSafe(call)).unwrap_or_else(|panic| {
        let told = panic.downcast_ref::<String>().cloned().or_else(|| panic.downcast_ref::<&str>().map(|text| text.to_string()));
        Err(format!("Goftar failed: {}", told.unwrap_or_default()))
    });
    let (sound, json, error) = match done {
        Ok((sound, json)) => (sound, json, None),
        Err(error) => (Vec::new(), Value::Null, Some(c_string(error))),
    };
    Box::into_raw(Box::new(GoftarResult { sound, bytes: Vec::new(), json: c_string(json.to_string()), error }))
}

/// # Safety
/// `text` is null or a C string.
unsafe fn read<T: for<'a> Deserialize<'a>>(text: *const c_char) -> Result<T, String> {
    let text = if text.is_null() { "{}" } else { CStr::from_ptr(text).to_str().map_err(|_| "The request is not UTF-8")? };
    serde_json::from_str(text).map_err(|error| format!("The request is not understood: {error}"))
}
/// # Safety
/// `sound` points to `count` floats, or is null when there are none.
unsafe fn samples<'a>(sound: *const f32, count: usize) -> &'a [f32] {
    if sound.is_null() {
        &[]
    } else {
        std::slice::from_raw_parts(sound, count)
    }
}
unsafe fn known<'a>(goftar: *const Goftar) -> Result<&'a Goftar, String> {
    goftar.as_ref().ok_or_else(|| "Goftar is closed".into())
}

#[no_mangle]
pub extern "C" fn goftar_version() -> *const c_char {
    concat!(env!("CARGO_PKG_VERSION"), "\0").as_ptr().cast()
}

/// Opens Goftar; it loads nothing yet. On failure it returns null and, when `error` is not null, a result that tells why.
/// # Safety
/// `options` is null or a C string; `error` is null or may be written to.
#[no_mangle]
pub unsafe extern "C" fn goftar_open(options: *const c_char, error: *mut *mut GoftarResult) -> *mut Goftar {
    match read::<Options>(options) {
        Ok(options) => Box::into_raw(Box::new(Goftar::new(options))),
        Err(told) => {
            if !error.is_null() {
                *error = answer(|| Err(told));
            }
            null_mut()
        }
    }
}

/// # Safety
/// `goftar` came from `goftar_open` and no call with it is running.
#[no_mangle]
pub unsafe extern "C" fn goftar_close(goftar: *mut Goftar) {
    if !goftar.is_null() {
        drop(Box::from_raw(goftar));
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Wanted {
    #[serde(default = "both")]
    languages: Vec<Language>,
}
fn both() -> Vec<Language> {
    vec![Language::Fa, Language::En]
}
/// Bytes done, bytes in all, and what was given to `goftar_download`. It returns 0 to stop.
pub type Progress = Option<unsafe extern "C" fn(u64, u64, *mut c_void) -> c_int>;

/// # Safety
/// `goftar` is open and `request` is null or a C string; `progress` may be called with `context` from this thread until the call is over.
#[no_mangle]
pub unsafe extern "C" fn goftar_download(
    goftar: *const Goftar,
    request: *const c_char,
    progress: Progress,
    context: *mut c_void,
) -> *mut GoftarResult {
    answer(|| {
        known(goftar)?.download(&read::<Wanted>(request)?.languages, &mut |done, total| {
            progress.is_none_or(|report| report(done, total, context) != 0)
        })?;
        Ok((Vec::new(), Value::Null))
    })
}

fn spoken(spoken: goftar_core::speech::Spoken) -> (Vec<f32>, Value) {
    let json = json!({ "rate": goftar_core::audio::RATE, "words": spoken.words, "report": spoken.report });
    (spoken.sound, json)
}

/// # Safety
/// `goftar` is open and `request` is a C string.
#[no_mangle]
pub unsafe extern "C" fn goftar_say(goftar: *const Goftar, request: *const c_char) -> *mut GoftarResult {
    answer(|| Ok(spoken(known(goftar)?.say(&read::<Say>(request)?)?)))
}

/// A part of the speech, which the receiver frees, and what was given to `goftar_stream`. It returns 0 to stop.
pub type Hear = Option<unsafe extern "C" fn(*mut GoftarResult, *mut c_void) -> c_int>;

/// # Safety
/// As for `goftar_say`; `hear` is called with `context` from this thread until the call is over, and does not call Goftar itself.
#[no_mangle]
pub unsafe extern "C" fn goftar_stream(
    goftar: *const Goftar,
    request: *const c_char,
    hear: Hear,
    context: *mut c_void,
) -> *mut GoftarResult {
    answer(|| {
        let hear = hear.ok_or("Nobody hears the stream")?;
        known(goftar)?.stream(&read::<Say>(request)?, &mut |part| hear(answer(|| Ok(spoken(part))), context) != 0)?;
        Ok((Vec::new(), Value::Null))
    })
}

/// # Safety
/// As for `goftar_say`; `sound` points to `count` floats.
#[no_mangle]
pub unsafe extern "C" fn goftar_follow(
    goftar: *const Goftar,
    request: *const c_char,
    sound: *const f32,
    count: usize,
    rate: u32,
) -> *mut GoftarResult {
    answer(|| Ok(spoken(known(goftar)?.follow(&read::<Say>(request)?, samples(sound, count), rate)?)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recording {
    #[serde(default)]
    language: Language,
}
/// # Safety
/// As for `goftar_follow`.
#[no_mangle]
pub unsafe extern "C" fn goftar_transcribe(
    goftar: *const Goftar,
    request: *const c_char,
    sound: *const f32,
    count: usize,
    rate: u32,
) -> *mut GoftarResult {
    answer(|| {
        let words = known(goftar)?.transcribe(samples(sound, count), rate, read::<Recording>(request)?.language)?;
        let text = words.iter().map(|word| word.text.as_str()).collect::<Vec<_>>().join(" ");
        Ok((Vec::new(), json!({ "text": text, "words": words })))
    })
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NewVoice {
    name: String,
    #[serde(default)]
    mood: Mood,
}
/// # Safety
/// As for `goftar_follow`.
#[no_mangle]
pub unsafe extern "C" fn goftar_add_voice(
    goftar: *const Goftar,
    request: *const c_char,
    clip: *const f32,
    count: usize,
    rate: u32,
) -> *mut GoftarResult {
    answer(|| {
        let NewVoice { name, mood } = read(request)?;
        known(goftar)?.add_voice(&name, mood, samples(clip, count), rate)?;
        Ok((Vec::new(), Value::Null))
    })
}
/// # Safety
/// As for `goftar_say`; the request is `{"name": "…"}`.
#[no_mangle]
pub unsafe extern "C" fn goftar_remove_voice(goftar: *const Goftar, request: *const c_char) -> *mut GoftarResult {
    answer(|| {
        known(goftar)?.remove_voice(&read::<NewVoice>(request)?.name);
        Ok((Vec::new(), Value::Null))
    })
}
/// # Safety
/// `goftar` is open.
#[no_mangle]
pub unsafe extern "C" fn goftar_voices(goftar: *const Goftar) -> *mut GoftarResult {
    answer(|| Ok((Vec::new(), json!(known(goftar)?.voices()))))
}

/// Reads a WAV file as mono floats at 24 kHz.
/// # Safety
/// `bytes` points to `count` bytes.
#[no_mangle]
pub unsafe extern "C" fn goftar_read_wav(bytes: *const u8, count: usize) -> *mut GoftarResult {
    answer(|| {
        let bytes = if bytes.is_null() { &[] } else { std::slice::from_raw_parts(bytes, count) };
        Ok((wav::read(bytes)?, json!({ "rate": goftar_core::audio::RATE })))
    })
}

/// A sound of Goftar as a WAV file of 16 bits, in `goftar_result_bytes`.
/// # Safety
/// `sound` points to `count` floats.
#[no_mangle]
pub unsafe extern "C" fn goftar_write_wav(sound: *const f32, count: usize) -> *mut GoftarResult {
    let bytes = wav::write(samples(sound, count));
    Box::into_raw(Box::new(GoftarResult { sound: Vec::new(), bytes, json: c_string("null".into()), error: None }))
}

/// The message of a call that failed; null when it did not.
/// # Safety
/// `result` came from a call and was not freed; what is returned lives as long as it does. This holds for the functions below too.
#[no_mangle]
pub unsafe extern "C" fn goftar_result_error(result: *const GoftarResult) -> *const c_char {
    result.as_ref().and_then(|result| result.error.as_ref()).map_or(std::ptr::null(), |error| error.as_ptr())
}
/// # Safety
/// See `goftar_result_error`.
#[no_mangle]
pub unsafe extern "C" fn goftar_result_json(result: *const GoftarResult) -> *const c_char {
    result.as_ref().map_or(std::ptr::null(), |result| result.json.as_ptr())
}
/// # Safety
/// See `goftar_result_error`.
#[no_mangle]
pub unsafe extern "C" fn goftar_result_sound(result: *const GoftarResult) -> *const f32 {
    result.as_ref().map_or(std::ptr::null(), |result| result.sound.as_ptr())
}
/// # Safety
/// See `goftar_result_error`.
#[no_mangle]
pub unsafe extern "C" fn goftar_result_count(result: *const GoftarResult) -> usize {
    result.as_ref().map_or(0, |result| result.sound.len())
}
/// # Safety
/// See `goftar_result_error`.
#[no_mangle]
pub unsafe extern "C" fn goftar_result_bytes(result: *const GoftarResult) -> *const u8 {
    result.as_ref().map_or(std::ptr::null(), |result| result.bytes.as_ptr())
}
/// # Safety
/// See `goftar_result_error`.
#[no_mangle]
pub unsafe extern "C" fn goftar_result_size(result: *const GoftarResult) -> usize {
    result.as_ref().map_or(0, |result| result.bytes.len())
}
/// # Safety
/// `result` came from a call and is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn goftar_result_free(result: *mut GoftarResult) {
    if !result.is_null() {
        drop(Box::from_raw(result));
    }
}
