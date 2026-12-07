//! Peaks cached on disk.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::UNIX_EPOCH;

use studio_core::{SampleBuffer, WaveformPeaks};
use studio_utils::paths::cache_dir;

use super::compute::compute_peaks;
use crate::config::{PEAK_CACHE_DIR, PEAK_FILE_EXTENSION, PEAK_TEMP_EXTENSION};
use crate::error::MediaError;

/// Keeps concurrent writers of one key off each other's temp file.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Peak files keyed by source path, size and modification time.
#[derive(Debug, Clone)]
pub struct PeakCache {
    dir: PathBuf,
}

impl PeakCache {
    /// Uses the app cache directory.
    pub fn open() -> Result<PeakCache, MediaError> {
        PeakCache::in_dir(cache_dir()?.join(PEAK_CACHE_DIR))
    }

    pub(crate) fn in_dir(dir: PathBuf) -> Result<PeakCache, MediaError> {
        std::fs::create_dir_all(&dir)?;
        Ok(PeakCache { dir })
    }

    /// Returns cached peaks for `path`, computing them from `buffer` on a miss.
    pub fn get_or_compute(
        &self,
        path: &Path,
        buffer: &SampleBuffer,
    ) -> Result<WaveformPeaks, MediaError> {
        let file = self.file_for(path)?;
        if let Some(peaks) = read(&file, buffer) {
            return Ok(peaks);
        }
        let peaks = compute_peaks(buffer);
        // The peaks are still good when the cache cannot be written.
        if let Err(error) = write(&file, &peaks) {
            tracing::warn!(%error, path = %file.display(), "could not write the peak cache");
        }
        Ok(peaks)
    }

    fn file_for(&self, path: &Path) -> Result<PathBuf, MediaError> {
        let metadata = std::fs::metadata(path)?;
        let modified = metadata
            .modified()?
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_nanos());
        let mut hasher = blake3::Hasher::new();
        let bytes = path.as_os_str().as_encoded_bytes();
        hasher.update(&(bytes.len() as u64).to_le_bytes());
        hasher.update(bytes);
        hasher.update(&metadata.len().to_le_bytes());
        hasher.update(&modified.to_le_bytes());
        let mut name = PathBuf::from(hasher.finalize().to_hex().as_str());
        name.set_extension(PEAK_FILE_EXTENSION);
        Ok(self.dir.join(name))
    }
}

/// The cached peaks if they match `buffer`. A corrupt file is deleted.
fn read(file: &Path, buffer: &SampleBuffer) -> Option<WaveformPeaks> {
    let bytes = std::fs::read(file).ok()?;
    match postcard::from_bytes::<WaveformPeaks>(&bytes) {
        // The same file decoded at another rate has another length.
        Ok(peaks) => {
            (peaks.frames == buffer.frames && peaks.channels == buffer.channels).then_some(peaks)
        }
        Err(error) => {
            tracing::warn!(%error, path = %file.display(), "removing a corrupt peak file");
            if let Err(error) = std::fs::remove_file(file) {
                tracing::warn!(%error, "could not remove the corrupt peak file");
            }
            None
        }
    }
}

/// Writes through a temp file so readers never see half a file.
fn write(file: &Path, peaks: &WaveformPeaks) -> Result<(), MediaError> {
    let bytes = postcard::to_stdvec(peaks)?;
    let unique = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let temp = file.with_extension(format!(
        "{}-{unique}.{PEAK_TEMP_EXTENSION}",
        std::process::id()
    ));
    let result = std::fs::File::create(&temp)
        .and_then(|mut output| output.write_all(&bytes))
        .and_then(|()| std::fs::rename(&temp, file));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    Ok(result?)
}

#[cfg(test)]
mod tests;
