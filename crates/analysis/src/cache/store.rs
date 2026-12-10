//! One JSON file per analyzed audio file.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};
use studio_utils::paths::cache_dir;

use crate::analyze::analyze_file;
use crate::config::{
    ANALYSIS_CACHE_DIR, ANALYSIS_VERSION, CACHE_FILE_EXTENSION, CACHE_TEMP_EXTENSION,
};
use crate::error::AnalysisError;
use crate::types::Analysis;

/// Keeps concurrent writers of one entry off each other's temp file.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Analysis results keyed by canonical path, size and modification time.
#[derive(Debug, Clone)]
pub struct AnalysisCache {
    dir: PathBuf,
}

/// What a cache file holds. The key fields are checked on every read.
#[derive(Debug, Serialize, Deserialize)]
struct Entry {
    version: u32,
    path: PathBuf,
    size: u64,
    modified_nanos: u128,
    analysis: Analysis,
}

/// Identity of a file on disk at one moment.
struct FileKey {
    path: PathBuf,
    size: u64,
    modified_nanos: u128,
}

impl AnalysisCache {
    /// Uses `analysis/` inside the app cache directory.
    pub fn open() -> Result<AnalysisCache, AnalysisError> {
        AnalysisCache::in_dir(cache_dir()?.join(ANALYSIS_CACHE_DIR))
    }

    /// Uses `dir`, creating it if missing.
    pub fn in_dir(dir: impl Into<PathBuf>) -> Result<AnalysisCache, AnalysisError> {
        let dir = dir.into();
        std::fs::create_dir_all(&dir).map_err(|error| AnalysisError::io(&dir, error))?;
        Ok(AnalysisCache { dir })
    }

    /// Directory holding the entries.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The cached analysis when `path` is unchanged since it was stored.
    pub fn get(&self, path: &Path) -> Result<Option<Analysis>, AnalysisError> {
        let key = file_key(path)?;
        Ok(self.read(&key))
    }

    /// Stores `analysis` for the current state of `path`.
    pub fn insert(&self, path: &Path, analysis: &Analysis) -> Result<(), AnalysisError> {
        let key = file_key(path)?;
        self.write(key, analysis.clone())
    }

    /// Cached analysis, or a fresh one that is then stored. The flag is true on a hit.
    pub fn get_or_analyze(&self, path: &Path) -> Result<(Analysis, bool), AnalysisError> {
        let key = file_key(path)?;
        if let Some(analysis) = self.read(&key) {
            return Ok((analysis, true));
        }
        let analysis = analyze_file(&key.path)?;
        // The result is still good when the cache cannot be written.
        if let Err(error) = self.write(key, analysis.clone()) {
            tracing::warn!(%error, "could not write the analysis cache");
        }
        Ok((analysis, false))
    }

    fn entry_file(&self, path: &Path) -> PathBuf {
        let hash = blake3::hash(path.as_os_str().as_encoded_bytes());
        let mut name = PathBuf::from(hash.to_hex().as_str());
        name.set_extension(CACHE_FILE_EXTENSION);
        self.dir.join(name)
    }

    /// A stale or corrupt entry reads as a miss.
    fn read(&self, key: &FileKey) -> Option<Analysis> {
        let file = self.entry_file(&key.path);
        let bytes = std::fs::read(&file).ok()?;
        match serde_json::from_slice::<Entry>(&bytes) {
            Ok(entry) => (entry.version == ANALYSIS_VERSION
                && entry.path == key.path
                && entry.size == key.size
                && entry.modified_nanos == key.modified_nanos)
                .then_some(entry.analysis),
            Err(error) => {
                tracing::warn!(%error, path = %file.display(), "ignoring a corrupt analysis entry");
                None
            }
        }
    }

    /// Writes through a temp file so readers never see half an entry.
    fn write(&self, key: FileKey, analysis: Analysis) -> Result<(), AnalysisError> {
        let file = self.entry_file(&key.path);
        let entry = Entry {
            version: ANALYSIS_VERSION,
            path: key.path,
            size: key.size,
            modified_nanos: key.modified_nanos,
            analysis,
        };
        let bytes = serde_json::to_vec_pretty(&entry)?;
        let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let temp = file.with_extension(format!(
            "{}-{unique}.{CACHE_TEMP_EXTENSION}",
            std::process::id()
        ));
        let result = std::fs::File::create(&temp)
            .and_then(|mut output| output.write_all(&bytes))
            .and_then(|()| std::fs::rename(&temp, &file));
        if result.is_err() {
            let _ = std::fs::remove_file(&temp);
        }
        result.map_err(|error| AnalysisError::io(file, error))
    }
}

fn file_key(path: &Path) -> Result<FileKey, AnalysisError> {
    let canonical = std::fs::canonicalize(path).map_err(|error| AnalysisError::io(path, error))?;
    let metadata = std::fs::metadata(&canonical).map_err(|error| AnalysisError::io(path, error))?;
    let modified_nanos = metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |elapsed| elapsed.as_nanos());
    Ok(FileKey {
        path: canonical,
        size: metadata.len(),
        modified_nanos,
    })
}
