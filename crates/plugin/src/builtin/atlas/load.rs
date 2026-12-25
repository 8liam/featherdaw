//! Turns a layer's `AtlasPatch` into a playable `Patch`. Runs in factory
//! creation on the UI thread, never on the audio thread. Loaded files are
//! shared through a cache keyed by path, preset and modification time, so
//! re-creating the processor (a parameter check, an undo) does not decode a
//! large SoundFont again.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::time::SystemTime;

use studio_utils::parallel;

use super::builtin_patches::builtin;
use super::config::{ATLAS_BUILTIN_PATCHES, ATLAS_ID, SFZ_EXTENSION};
use super::patch::{Patch, SampleData};
use super::state::{AtlasPatch, is_sf2};
use super::{sf2, sfz};
use crate::builtin::sampler::decode_file;
use crate::{PluginError, ProcessorId};

type Key = (PathBuf, u16, Option<SystemTime>, u64);

fn cache() -> &'static Mutex<HashMap<Key, Weak<Patch>>> {
    static CACHE: OnceLock<Mutex<HashMap<Key, Weak<Patch>>>> = OnceLock::new();
    CACHE.get_or_init(Mutex::default)
}

pub(super) fn failed(reason: impl std::fmt::Display) -> PluginError {
    PluginError::CreateFailed {
        id: ProcessorId::new(ATLAS_ID),
        reason: reason.to_string(),
    }
}

/// The reason inside a decode error, without the sampler's id.
fn reason(error: PluginError) -> String {
    match error {
        PluginError::CreateFailed { reason, .. } | PluginError::InvalidState { reason, .. } => {
            reason
        }
        other => other.to_string(),
    }
}

fn unknown_builtin(name: &str) -> PluginError {
    failed(format!(
        "no built-in patch is called \"{name}\"; choose one of {}",
        ATLAS_BUILTIN_PATCHES.join(", ")
    ))
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn open(path: &Path) -> Result<fs::File, String> {
    fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))
}

fn is_sfz(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(SFZ_EXTENSION))
}

/// Checks `patch` without decoding audio. See `check_atlas_patch`.
pub(super) fn check(patch: &AtlasPatch) -> Result<(), PluginError> {
    let (path, preset) = match patch {
        AtlasPatch::Builtin { name } => {
            return if ATLAS_BUILTIN_PATCHES
                .iter()
                .any(|known| known.eq_ignore_ascii_case(name))
            {
                Ok(())
            } else {
                Err(unknown_builtin(name))
            };
        }
        AtlasPatch::File { path, preset } => (path, *preset),
    };
    if is_sf2(path) {
        let count = sf2_presets(path)?.len();
        if usize::from(preset) >= count {
            return Err(failed(format!(
                "preset {preset} does not exist; the SoundFont has {count}"
            )));
        }
        return Ok(());
    }
    if !is_sfz(path) {
        return Err(failed(format!(
            "{}: not an .sfz or .sf2 file",
            path.display()
        )));
    }
    let bytes = read(path).map_err(failed)?;
    let base = path.parent().unwrap_or(Path::new(""));
    let regions = sfz::parse(&String::from_utf8_lossy(&bytes), base).map_err(failed)?;
    match regions.iter().find(|region| !region.path.is_file()) {
        Some(missing) => Err(failed(format!(
            "{}: sample file is missing",
            missing.path.display()
        ))),
        None => Ok(()),
    }
}

/// Loads `patch`, from the cache when the file has not changed.
pub(super) fn load(patch: &AtlasPatch) -> Result<Arc<Patch>, PluginError> {
    match patch {
        AtlasPatch::Builtin { name } => builtin(name).ok_or_else(|| unknown_builtin(name)),
        AtlasPatch::File { path, preset } => {
            let meta =
                fs::metadata(path).map_err(|e| failed(format!("{}: {e}", path.display())))?;
            let key = (path.clone(), *preset, meta.modified().ok(), meta.len());
            let mut cache = cache().lock().unwrap_or_else(PoisonError::into_inner);
            if let Some(found) = cache.get(&key).and_then(Weak::upgrade) {
                return Ok(found);
            }
            cache.retain(|_, patch| patch.strong_count() > 0);
            let loaded = Arc::new(load_file(path, *preset).map_err(failed)?);
            cache.insert(key, Arc::downgrade(&loaded));
            Ok(loaded)
        }
    }
}

fn load_file(path: &Path, preset: u16) -> Result<Patch, String> {
    if is_sf2(path) {
        return sf2::load(&mut open(path)?, usize::from(preset));
    }
    if !is_sfz(path) {
        return Err(format!("{}: not an .sfz or .sf2 file", path.display()));
    }
    load_sfz(path)
}

fn load_sfz(path: &Path) -> Result<Patch, String> {
    let bytes = read(path)?;
    let text = String::from_utf8_lossy(&bytes);
    let base = path.parent().unwrap_or(Path::new(""));
    let parsed = sfz::parse(&text, base)?;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut known: HashMap<PathBuf, usize> = HashMap::new();
    let mut regions = Vec::with_capacity(parsed.len());
    for sfz::SfzRegion {
        path: file,
        mut region,
    } in parsed
    {
        region.sample = *known.entry(file).or_insert_with_key(|file| {
            files.push(file.clone());
            files.len() - 1
        });
        regions.push(region);
    }
    let samples = parallel::map(&files, parallel::all_cores(), |file| {
        let (rate, frames) = decode_file(file).map_err(reason)?;
        Ok(Arc::new(SampleData::Stereo { rate, frames }))
    })
    .into_iter()
    .collect::<Result<Vec<_>, String>>()?;
    for region in &mut regions {
        region.fit(samples[region.sample].len());
    }
    Ok(Patch { samples, regions })
}

/// The sample files an SFZ file at `path` plays, each once, in region
/// order. Any other file has none. Audio is not decoded.
pub fn sfz_sample_files(path: &Path) -> Result<Vec<PathBuf>, PluginError> {
    if !is_sfz(path) {
        return Ok(Vec::new());
    }
    let bytes = read(path).map_err(failed)?;
    let text = String::from_utf8_lossy(&bytes);
    let base = path.parent().unwrap_or(Path::new(""));
    let mut files: Vec<PathBuf> = Vec::new();
    for region in sfz::parse(&text, base).map_err(failed)? {
        if !files.contains(&region.path) {
            files.push(region.path);
        }
    }
    Ok(files)
}

/// Preset names of the SF2 file at `path`, in file order.
pub fn sf2_presets(path: &Path) -> Result<Vec<String>, PluginError> {
    sf2::preset_names(&mut open(path).map_err(failed)?).map_err(failed)
}
