//! Peaks cached on disk.

use std::path::{Path, PathBuf};

use studio_core::{SampleBuffer, WaveformPeaks};
use studio_utils::paths::cache_dir;

use super::compute::compute_peaks;
use crate::config::PEAK_CACHE_DIR;
use crate::error::MediaError;

/// Peak files keyed by source path, size and modification time.
#[derive(Debug, Clone)]
pub struct PeakCache {
    _dir: PathBuf,
}

impl PeakCache {
    /// Uses the app cache directory.
    pub fn open() -> Result<PeakCache, MediaError> {
        Ok(PeakCache {
            _dir: cache_dir()?.join(PEAK_CACHE_DIR),
        })
    }

    /// Returns cached peaks for `path`, computing them from `buffer` on a miss.
    pub fn get_or_compute(
        &self,
        _path: &Path,
        buffer: &SampleBuffer,
    ) -> Result<WaveformPeaks, MediaError> {
        // STUB(A): read and write the cache file.
        Ok(compute_peaks(buffer))
    }
}
