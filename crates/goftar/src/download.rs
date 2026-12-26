//! The download of the model files.

use crate::models::Asset;
use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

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
