//! The file a Filament resynthesizes. The blob names it as the Sampler's
//! does: a UTF-8 path or `pack:/` reference. Decoding and analysis finish in
//! factory creation, on the UI thread. A file that cannot be read leaves the
//! File source playing the first generated one and keeps the reference, so a
//! project survives a missing file.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use super::config::*;
use super::map::PartialMap;
use super::params::PLAYS_FILE;
use super::{analysis, picture};
use crate::builtin::sampler::sample::decode_file;
use crate::builtin::{sample_blob, sample_file};
use crate::{PluginError, ProcessorId, ProcessorState, StateBlob};

/// What tells one version of a file from another.
#[derive(Clone, PartialEq)]
struct Stamp {
    path: PathBuf,
    modified: Option<SystemTime>,
    length: u64,
}

/// The files analyzed last, newest at the end.
static CACHE: Mutex<Vec<(Stamp, Arc<PartialMap>)>> = Mutex::new(Vec::new());

fn failed(reason: impl std::fmt::Display) -> PluginError {
    PluginError::CreateFailed {
        id: ProcessorId::new(FILAMENT_ID),
        reason: reason.to_string(),
    }
}

/// Whether `path` names a picture Filament can turn into a spectrum.
pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            PICTURE_EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

/// Points a Filament state at an audio or PNG file and makes it play it;
/// other parameters keep their values.
pub fn set_resynthesis(state: &mut ProcessorState, path: &Path) {
    state.blob = sample_blob(path);
    let (param, value) = PLAYS_FILE;
    state.set_param(param, Some(value));
}

/// Reads and analyzes a file, so a caller can refuse a bad one up front. The
/// result is kept for the processor made next.
pub fn check_resynthesis(path: &Path) -> Result<(), PluginError> {
    analyzed(path).map(|_| ())
}

/// The map of the blob's file, if it names one that can be read.
pub(super) fn load(blob: &StateBlob) -> Option<Arc<PartialMap>> {
    analyzed(&sample_file(blob)?).ok()
}

fn analyzed(path: &Path) -> Result<Arc<PartialMap>, PluginError> {
    let about =
        std::fs::metadata(path).map_err(|error| failed(format!("{}: {error}", path.display())))?;
    let stamp = Stamp {
        path: path.to_path_buf(),
        modified: about.modified().ok(),
        length: about.len(),
    };
    let cached = |files: &[(Stamp, Arc<PartialMap>)]| {
        files
            .iter()
            .find(|(known, _)| *known == stamp)
            .map(|(_, map)| Arc::clone(map))
    };
    if let Some(map) = cached(&CACHE.lock().unwrap_or_else(PoisonError::into_inner)) {
        return Ok(map);
    }
    let map = if is_picture(path) {
        picture::load(path).map_err(|error| failed(format!("{}: {error}", path.display())))?
    } else {
        let (rate, frames) = decode_file(path)?;
        let limit = (rate * MAX_SECONDS) as usize;
        let mono: Vec<f64> = frames
            .iter()
            .take(limit)
            .map(|[left, right]| 0.5 * (f64::from(*left) + f64::from(*right)))
            .collect();
        analysis::analyze(rate, &mono)
    };
    let map = Arc::new(map);
    let mut files = CACHE.lock().unwrap_or_else(PoisonError::into_inner);
    if files.len() >= CACHED_FILES {
        files.remove(0);
    }
    files.push((stamp, Arc::clone(&map)));
    Ok(map)
}
