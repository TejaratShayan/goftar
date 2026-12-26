//! The model files: where they come from, and their download.

use goftar_core::Language;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

pub struct Asset {
    /// Under the folder of the models.
    pub name: String,
    pub url: String,
    pub size: u64,
    pub sha256: &'static str,
}

// Fixed revisions, so that a download can be checked against what was tried.
const POKKA: &str = "https://huggingface.co/bgub/pokka/resolve/b446ce463298e0b45565b8885c6ab5d74b5e141e/pokka-q8";
const TINYASR: &str = "https://huggingface.co/TelegramMessenger/TinyASR/resolve/7a22af6ecb5b28aab96afb92be6b528b079a4d7d/models";
const TINYASR_CODE: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/39021c5372df3d311c9968583c60331e03ab097b/web";

type Row = (&'static str, u64, &'static str);
const SPEAKING: &[Row] = &[
    ("config.json", 1683, "fdae4ba6ff648fcf19ab3fa12643a368f14ce7aa0cdfb2a7eecb14850301c23f"),
    ("tokenizer-v5.json", 961201, "631b948cc618319785a833f1d210b2d4c4278e7a2690cc0d559578e771036b46"),
    ("assets/en_us.json.gz", 1347651, "321b89f9cb51f374bee52c06d29a12af8bace6319266568d37c61185163f99b0"),
    ("assets/en_pos.bin.gz", 1289314, "27a7d8252ec54e0d1606bc749c2bb6ca30bd135a6b5ca90b1f0f3fdc8dd636e0"),
    ("model.safetensors", 486576568, "ab8ede4792d1efb9ac0d91825737ed9ae44c7ffdb93ef98463a57afc1f11b514"),
];
const LISTENING: &[Row] = &[
    ("tinyasr.wasm", 885977, "feaf674f85b66ff80243397f3c10f103d5eef92ffae277490601ea45af2eb0e7"),
    ("silero_vad.onnx.gz", 1936861, "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13"),
    ("fa.tzf.gz", 35815690, "88dce8f9af55e337f325834222808017fe5764a35e5a8ac52375b4779808e71f"),
    ("en-fa.tzf.gz", 30111631, "026ec5da9f9eede7619f2c18e1fe2766a389dd6368f998572d2edc7cb9e36411"),
];
/// Voices that Pokka brings, from recordings under CC0 or CC BY. Each of them can speak Persian and English.
const PRESETS: &[Row] = &[
    ("en-au-m", 8608, "55945123010e36f855275dfdda94ac04ca15f609497daad2ef555a25b3fef396"),
    ("en-gb-f", 8608, "a751f195ef83bce4785d766a00def0a60134a8dc4699115de21ad01098ae3497"),
    ("en-gb-m", 8608, "4c4d727291d330dc415f79d0b247a0d00ca6677477eb75eb9fc30677f5159f1f"),
    ("en-gb-m2", 8608, "151a3a720d9350896836b28ef1ecafd3e61956b8bc072d43d31fbe1b6c9925b1"),
    ("en-gb-m3", 6296, "bf5104d9a2a7984f06797330b73848f049da648324b34b21afc5704e338b7d2c"),
    ("en-intl-f", 8608, "46e70765937a0d45d8a5e59133f45fec5f53676e48c603828c97f83a7b5c13b8"),
    ("en-intl-m", 8616, "2882f57827e82754390c290779cac03889acde3407a97132f44e582796eab0b5"),
    ("en-us-f", 8608, "be449ded6dae9556589dde9accdc56328596982e68df619246ee73a526fd2989"),
    ("en-us-f2", 8616, "b47676c4fb205cb32ae8b869f8787d30d54c2ded50cd62e2a0730eb6b257ab5a"),
    ("en-us-m", 7112, "c6087d75fbc9541d9a7697be533c83bc1f32cb2960104d879ecab9a6cdc207f5"),
    ("en-us-m2", 8616, "602350dde103ab48ba053445220bbbf92c23f1a3854cf4f312ee56c93b738247"),
    ("fa", 8568, "a833a0831d6aead58444c5a7dd1129a2ea5dec3543ac988719a14bff5df32ee4"),
];

pub fn speaking() -> Vec<Asset> {
    SPEAKING
        .iter()
        .map(|&(name, size, sha256)| Asset { name: format!("pokka/{name}"), url: format!("{POKKA}/{name}"), size, sha256 })
        .collect()
}
/// The files that hear one language. One model knows both; the one that knows only Persian hears it a little better (97.8 against 96.8 %).
pub fn listening(language: Language) -> Vec<Asset> {
    let other = listening_model(if language == Language::Fa { Language::En } else { Language::Fa });
    let from = |name: &str| if name.ends_with(".wasm") { TINYASR_CODE } else { TINYASR };
    let rows = LISTENING.iter().filter(|row| row.0 != other);
    rows.map(|&(name, size, sha256)| Asset {
        name: format!("tinyasr/{name}"),
        url: format!("{}/{name}", from(name)),
        size,
        sha256,
    })
    .collect()
}
pub fn listening_model(language: Language) -> &'static str {
    match language {
        Language::Fa => "fa.tzf.gz",
        Language::En => "en-fa.tzf.gz",
    }
}
pub fn preset(id: &str) -> Option<Asset> {
    PRESETS.iter().find(|row| row.0 == id).map(|&(id, size, sha256)| Asset {
        name: format!("pokka/voices/presets/{id}.safetensors"),
        url: format!("{POKKA}/voices/presets/{id}.safetensors"),
        size,
        sha256,
    })
}
pub fn preset_names() -> impl Iterator<Item = &'static str> {
    PRESETS.iter().map(|row| row.0)
}

/// `GOFTAR_MODELS`, or a folder of the user, so that all programs share one download.
pub fn default_folder() -> PathBuf {
    if let Some(chosen) = std::env::var_os("GOFTAR_MODELS") {
        return chosen.into();
    }
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
    Path::new(&home).join(".goftar").join("models")
}

const ATTEMPTS: u32 = 6; // in a row without a byte

/// Gets the files that are not there yet. `report` hears how many bytes of how many are done, and stops the download by saying `false`.
pub fn download(folder: &Path, assets: &[Asset], report: &mut dyn FnMut(u64, u64) -> bool) -> Result<(), String> {
    let total = assets.iter().map(|asset| asset.size).sum();
    let mut done = 0;
    for asset in assets {
        let target = folder.join(&asset.name);
        if !target.exists() {
            fetch(asset, &target, &mut |size| report(done + size, total))?;
        }
        done += asset.size;
        if !report(done, total) {
            return Err("The download was stopped".into());
        }
    }
    Ok(())
}

fn fetch(asset: &Asset, target: &Path, report: &mut dyn FnMut(u64) -> bool) -> Result<(), String> {
    let told = |error: std::io::Error| format!("{}: {error}", target.display());
    fs::create_dir_all(target.parent().unwrap_or(target)).map_err(told)?;
    // Another process may be loading the same file, so each writes one of its own; what is left of an earlier try is used again.
    let mut part = target.as_os_str().to_owned();
    part.push(".part");
    let part = PathBuf::from(part);
    let mut failures = 0;
    loop {
        let have = fs::metadata(&part).map_or(0, |file| file.len());
        let got = if have < asset.size { receive(asset, &part, have, report) } else { Ok(()) };
        let error = match got {
            Ok(()) if is_right(&part, asset).map_err(told)? => return fs::rename(&part, target).map_err(told),
            Ok(()) => {
                fs::remove_file(&part).map_err(told)?;
                failures = failures.max(ATTEMPTS - 2); // wrong content rarely gets right
                format!("{} is not the expected file; a filter or a login page may stand in between", asset.url)
            }
            Err(Failure::Final(error)) => return Err(error),
            Err(Failure::Passing(error)) => error,
        };
        // Only tries in a row count: a line that drops now and then still gets the whole file.
        failures = if fs::metadata(&part).map_or(0, |file| file.len()) > have { 1 } else { failures + 1 };
        if failures >= ATTEMPTS {
            return Err(error);
        }
        std::thread::sleep(Duration::from_secs(1 << (failures - 1)));
    }
}

enum Failure {
    Final(String),
    Passing(String),
}

fn receive(asset: &Asset, part: &Path, have: u64, report: &mut dyn FnMut(u64) -> bool) -> Result<(), Failure> {
    let agent = ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(20)).timeout_read(Duration::from_secs(30)).build();
    let mut request = agent.get(&asset.url).set("User-Agent", "goftar");
    if have > 0 {
        request = request.set("Range", &format!("bytes={have}-"));
    }
    let response = request.call().map_err(|error| match error {
        ureq::Error::Status(code, _) if code < 500 && code != 429 && code != 416 => {
            Failure::Final(format!("{}: HTTP {code}", asset.url))
        }
        error => Failure::Passing(error.to_string()),
    })?;
    let goes_on = response.status() == 206;
    let written = |error: std::io::Error| Failure::Final(format!("{}: {error}", part.display()));
    let mut file = OpenOptions::new().create(true).write(true).append(goes_on).truncate(!goes_on).open(part).map_err(written)?;
    let mut size = if goes_on { have } else { 0 };
    let mut body = response.into_reader().take(asset.size - size);
    let mut block = vec![0; 1 << 18];
    loop {
        let read = body.read(&mut block).map_err(|error| Failure::Passing(error.to_string()))?;
        if read == 0 {
            return if size == asset.size {
                Ok(())
            } else {
                Err(Failure::Passing(format!("{}: cut off at {size} bytes", asset.url)))
            };
        }
        file.write_all(&block[..read]).map_err(written)?;
        size += read as u64;
        if !report(size) {
            return Err(Failure::Final("The download was stopped".into()));
        }
    }
}

fn is_right(file: &Path, asset: &Asset) -> std::io::Result<bool> {
    let mut hash = Sha256::new();
    let size = std::io::copy(&mut File::open(file)?, &mut hash)?;
    let digest: String = hash.finalize().iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(size == asset.size && digest == asset.sha256)
}
