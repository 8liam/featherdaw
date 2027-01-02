//! The file a Filament resynthesizes. The blob names it as the Sampler's
//! does: a UTF-8 path or `pack:/` reference. Analysis takes a while, so the app
//! runs `analyze_resynthesis` in the background first; factory creation then
//! finds the result, and only reads the file itself without one. A file that cannot be read leaves the
//! File source playing the first generated one and keeps the reference, so a
//! project survives a missing file.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};
use std::time::SystemTime;

use super::config::*;
use super::map::PartialMap;
use super::params::PLAYS_FILE;
use super::{analysis, picture};
use crate::builtin::sampler::sample::decode_file;
use crate::builtin::{sample_blob, sample_file};
use crate::{PluginError, ProcessorConfig, ProcessorId, ProcessorState, StateBlob};

/// What tells one version of a file from another.
#[derive(Clone, PartialEq)]
struct Stamp {
    path: PathBuf,
    modified: Option<SystemTime>,
    length: u64,
}

/// A file read before. The map stays known as long as anything plays it.
struct Known {
    stamp: Stamp,
    map: Result<Weak<PartialMap>, PluginError>,
}

/// The files read so far, and the maps used last, newest at the end.
struct Cache {
    known: Vec<Known>,
    recent: VecDeque<Arc<PartialMap>>,
    /// Most bytes `recent` takes.
    room: usize,
}

static CACHE: Mutex<Cache> = Mutex::new(Cache {
    known: Vec::new(),
    recent: VecDeque::new(),
    room: CACHED_BYTES,
});

impl Cache {
    fn get(&mut self, stamp: &Stamp) -> Option<Result<Arc<PartialMap>, PluginError>> {
        let known = self.known.iter().find(|known| known.stamp == *stamp)?;
        match &known.map {
            Ok(map) => {
                let map = map.upgrade()?;
                self.keep(&map);
                Some(Ok(map))
            }
            Err(error) => Some(Err(error.clone())),
        }
    }

    /// Makes `map` the newest, and lets the oldest go while there is no room.
    fn keep(&mut self, map: &Arc<PartialMap>) {
        self.recent.retain(|recent| !Arc::ptr_eq(recent, map));
        self.recent.push_back(Arc::clone(map));
        let mut bytes: usize = self.recent.iter().map(|map| map.bytes()).sum();
        while bytes > self.room && self.recent.len() > 1 {
            let oldest = self.recent.pop_front();
            bytes -= oldest.map_or(0, |map| map.bytes());
        }
    }

    fn put(&mut self, stamp: Stamp, map: &Result<Arc<PartialMap>, PluginError>) {
        self.known.retain(|known| {
            let lost = matches!(&known.map, Ok(map) if map.strong_count() == 0);
            known.stamp.path != stamp.path && !lost
        });
        if let Ok(map) = map {
            self.keep(map);
        }
        self.known.push(Known {
            stamp,
            map: map.as_ref().map(Arc::downgrade).map_err(Clone::clone),
        });
    }
}

fn cache() -> MutexGuard<'static, Cache> {
    CACHE.lock().unwrap_or_else(PoisonError::into_inner)
}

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

/// Reads and analyzes a file anew, telling `progress` how far it is, 0 to 1.
/// This takes seconds for a long file, so keep it off the UI thread. The
/// result is kept, and the processor made next finds it at once.
pub fn analyze_resynthesis(path: &Path, progress: &dyn Fn(f32)) -> Result<(), PluginError> {
    read(path, stamp(path)?, progress).map(|_| ())
}

/// Checks that a file can be resynthesized. Reads and analyzes it, unless
/// that was done before.
pub fn check_resynthesis(path: &Path) -> Result<(), PluginError> {
    analyzed(path).map(|_| ())
}

/// Whether a file still has to be analyzed before it can play. A file that
/// is missing, or that could not be read before, has nothing to wait for.
pub fn resynthesis_pending(path: &Path) -> bool {
    stamp(path).is_ok_and(|stamp| cache().get(&stamp).is_none())
}

/// The file `config` resynthesizes, if it is a Filament with one.
pub fn resynthesis_file(config: &ProcessorConfig) -> Option<PathBuf> {
    (config.processor.as_str() == FILAMENT_ID)
        .then(|| sample_file(&config.state.blob))
        .flatten()
}

/// The map of the blob's file, if it names one that can be read.
pub(super) fn load(blob: &StateBlob) -> Option<Arc<PartialMap>> {
    analyzed(&sample_file(blob)?).ok()
}

fn stamp(path: &Path) -> Result<Stamp, PluginError> {
    let about =
        std::fs::metadata(path).map_err(|error| failed(format!("{}: {error}", path.display())))?;
    Ok(Stamp {
        path: path.to_path_buf(),
        modified: about.modified().ok(),
        length: about.len(),
    })
}

fn analyzed(path: &Path) -> Result<Arc<PartialMap>, PluginError> {
    let stamp = stamp(path)?;
    if let Some(known) = cache().get(&stamp) {
        return known;
    }
    read(path, stamp, &|_| {})
}

fn read(path: &Path, stamp: Stamp, progress: &dyn Fn(f32)) -> Result<Arc<PartialMap>, PluginError> {
    let map = make(path, progress).map(Arc::new);
    cache().put(stamp, &map);
    map
}

fn make(path: &Path, progress: &dyn Fn(f32)) -> Result<PartialMap, PluginError> {
    if is_picture(path) {
        return picture::load(path).map_err(|error| failed(format!("{}: {error}", path.display())));
    }
    let (rate, frames) = decode_file(path)?;
    let limit = (rate * MAX_SECONDS) as usize;
    let mono: Vec<f64> = frames
        .iter()
        .take(limit)
        .map(|[left, right]| 0.5 * (f64::from(*left) + f64::from(*right)))
        .collect();
    Ok(analysis::analyze(rate, &mono, progress))
}

#[cfg(test)]
mod tests {
    use super::super::map::{GRID, Moment};
    use super::*;

    fn stamp(name: &str) -> Stamp {
        Stamp {
            path: name.into(),
            modified: None,
            length: 0,
        }
    }

    fn map() -> Result<Arc<PartialMap>, PluginError> {
        let moment = Moment {
            pitch: vec![0.0],
            amp: vec![1.0],
            drift: 0.0,
            noise: [0.0; GRID],
        };
        Ok(Arc::new(PartialMap::new(440.0, 1.0, &[moment])))
    }

    #[test]
    fn the_map_used_longest_ago_makes_room() {
        let mut cache = Cache {
            known: Vec::new(),
            recent: VecDeque::new(),
            room: 2 * map().map_or(0, |map| map.bytes()),
        };
        cache.put(stamp("a"), &map());
        cache.put(stamp("b"), &map());
        assert!(cache.get(&stamp("a")).is_some());
        cache.put(stamp("c"), &map());
        assert!(cache.get(&stamp("a")).is_some());
        assert!(cache.get(&stamp("b")).is_none());
        assert!(cache.get(&stamp("c")).is_some());
    }

    #[test]
    fn a_map_over_the_limit_is_still_kept() {
        let mut cache = Cache {
            known: Vec::new(),
            recent: VecDeque::new(),
            room: 0,
        };
        cache.put(stamp("a"), &map());
        assert!(cache.get(&stamp("a")).is_some());
    }
}
