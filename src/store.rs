//! The models on this computer: where they are, and how they get there. Every download is checked against the size and
//! SHA-256 built into the program before it is used.
use crate::catalog::{BASE, File, Lang, PACKS, PARA, VAD};
use crate::lang::{t, tf};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::PathBuf;

pub fn home() -> PathBuf {
    std::env::var_os("HAMNEVIS_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Hamnevis")))
        .unwrap_or_else(|| PathBuf::from("Hamnevis-data"))
}

pub fn path(f: &File) -> PathBuf {
    home().join("models").join(f.name)
}

fn missing(lang: &Lang) -> Vec<&'static File> {
    [&PACKS[lang.pack], &VAD, &PARA].into_iter().filter(|f| !path(f).is_file()).collect()
}

/// Bytes still to download before `lang` works; 0: ready.
pub fn needed(lang: &Lang) -> u64 {
    missing(lang).iter().map(|f| f.size).sum()
}

fn install(f: &File, gz: &[u8]) -> Result<(), String> {
    let hash: String = Sha256::digest(gz).iter().map(|b| format!("{b:02x}")).collect();
    if gz.len() as u64 != f.size || hash != f.sha256 {
        return Err(t("The download was incomplete or altered, so it was thrown away. Please try again.").into());
    }
    let mut data = Vec::new();
    flate2::read::GzDecoder::new(gz).read_to_end(&mut data).map_err(|e| tf("Cannot unpack the model: {}", &e.to_string()))?;
    let (to, tmp) = (path(f), path(f).with_extension("part"));
    let write = || {
        std::fs::create_dir_all(to.parent().unwrap())?;
        std::fs::write(&tmp, &data)?;
        std::fs::rename(&tmp, &to)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        tf("Cannot save the model: {}", &e.to_string())
    })
}

/// Downloads what `lang` needs. `report(share done)`: false cancels, which gives Ok(false).
pub fn download(lang: &Lang, report: &mut dyn FnMut(f32) -> bool) -> Result<bool, String> {
    let files = missing(lang);
    let (total, mut before) = (files.iter().map(|f| f.size).sum::<u64>().max(1), 0);
    for f in files {
        let mut gz = Vec::with_capacity(f.size as usize);
        let whole = fetch(&format!("{BASE}{}.gz", f.name), &mut |chunk| {
            gz.extend_from_slice(chunk);
            gz.len() as u64 <= f.size && report((before + gz.len() as u64) as f32 / total as f32)
        })?;
        if !whole && gz.len() as u64 <= f.size {
            return Ok(false);
        }
        install(f, &gz)?;
        before += f.size;
    }
    Ok(true)
}

#[cfg(windows)]
use crate::http::fetch;
#[cfg(not(windows))]
fn fetch(_: &str, _: &mut dyn FnMut(&[u8]) -> bool) -> Result<bool, String> {
    Err("downloads are only built for Windows".into())
}
