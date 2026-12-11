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

/// Loads `patch`, from the cache when the file has not changed.
pub(super) fn load(patch: &AtlasPatch) -> Result<Arc<Patch>, PluginError> {
    match patch {
        AtlasPatch::Builtin { name } => builtin(name).ok_or_else(|| {
            failed(format!(
                "no built-in patch is called \"{name}\"; choose one of {}",
                ATLAS_BUILTIN_PATCHES.join(", ")
            ))
        }),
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
        let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        return sf2::load(&bytes, usize::from(preset));
    }
    let is_sfz = path
        .extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case(SFZ_EXTENSION));
    if !is_sfz {
        return Err(format!("{}: not an .sfz or .sf2 file", path.display()));
    }
    load_sfz(path)
}

fn load_sfz(path: &Path) -> Result<Patch, String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes);
    let base = path.parent().unwrap_or(Path::new(""));
    let parsed = sfz::parse(&text, base)?;
    let mut files: Vec<PathBuf> = Vec::new();
    let mut samples: Vec<Arc<SampleData>> = Vec::new();
    let mut regions = Vec::with_capacity(parsed.len());
    for sfz::SfzRegion {
        path: file,
        mut region,
    } in parsed
    {
        let index = match files.iter().position(|known| *known == file) {
            Some(index) => index,
            None => {
                let (rate, frames) = decode_file(&file).map_err(reason)?;
                files.push(file);
                samples.push(Arc::new(SampleData::Stereo { rate, frames }));
                samples.len() - 1
            }
        };
        region.sample = index;
        region.fit(samples[index].len());
        regions.push(region);
    }
    Ok(Patch { samples, regions })
}

/// Preset names of the SF2 file at `path`, in file order.
pub fn sf2_presets(path: &Path) -> Result<Vec<String>, PluginError> {
    let bytes = fs::read(path).map_err(|e| failed(format!("{}: {e}", path.display())))?;
    sf2::preset_names(&bytes).map_err(failed)
}
