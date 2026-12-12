//! In-memory cache of song analyses, keyed like the studio-analysis cache:
//! canonical path, size and modification time. Overrides are applied after
//! the lookup, so they never change what is cached.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::UNIX_EPOCH;

use studio_analysis::song::{SongAnalysis, analyze_song};

use crate::config::cache::MAX_ENTRIES;
use crate::error::ReferenceError;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Key {
    path: PathBuf,
    size: u64,
    modified_nanos: u128,
}

type Entries = VecDeque<(Key, Arc<SongAnalysis>)>;

fn entries() -> &'static Mutex<Entries> {
    static ENTRIES: OnceLock<Mutex<Entries>> = OnceLock::new();
    ENTRIES.get_or_init(|| Mutex::new(VecDeque::new()))
}

fn key_of(path: &Path) -> Result<Key, ReferenceError> {
    let path = std::fs::canonicalize(path)?;
    let metadata = std::fs::metadata(&path)?;
    let modified_nanos = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |duration| duration.as_nanos());
    Ok(Key {
        path,
        size: metadata.len(),
        modified_nanos,
    })
}

/// The analysis of `path`, from the cache when the file is unchanged.
/// Returns whether it came from the cache.
pub fn analyze_cached(path: &Path) -> Result<(Arc<SongAnalysis>, bool), ReferenceError> {
    let key = key_of(path)?;
    // A poisoned lock only means another analysis panicked; the data is a cache.
    let found = {
        let guard = entries()
            .lock()
            .unwrap_or_else(|poison| poison.into_inner());
        guard
            .iter()
            .find(|(cached, _)| *cached == key)
            .map(|(_, analysis)| Arc::clone(analysis))
    };
    if let Some(analysis) = found {
        return Ok((analysis, true));
    }
    let analysis = Arc::new(
        analyze_song(path).map_err(|source| ReferenceError::Analysis {
            path: path.to_path_buf(),
            source,
        })?,
    );
    let mut guard = entries()
        .lock()
        .unwrap_or_else(|poison| poison.into_inner());
    guard.retain(|(cached, _)| cached.path != key.path);
    guard.push_back((key, Arc::clone(&analysis)));
    while guard.len() > MAX_ENTRIES {
        guard.pop_front();
    }
    Ok((analysis, false))
}
