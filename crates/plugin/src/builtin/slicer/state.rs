//! The Loop Slicer's saved state: the loop file and where its slices start.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::super::sample_kit::reference;
use super::super::sampler::sample_file;
use super::config::{BLOB_VERSION, MAX_SLICES};
use crate::StateBlob;

/// A loop and its slice starts, saved as the processor's JSON blob.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SlicerLoop {
    /// Format version of the blob.
    #[serde(default = "version")]
    pub version: u32,
    /// The loop file: a `pack:/` reference or an absolute path.
    pub path: String,
    /// Frames per second of the loop file.
    pub sample_rate: u32,
    /// Length of the loop in frames.
    pub frames: u64,
    /// First frame of each slice, ascending, each below `frames`. Slice `n`
    /// plays on base key + n and ends where slice `n + 1` starts.
    pub starts: Vec<u64>,
}

fn version() -> u32 {
    BLOB_VERSION
}

impl SlicerLoop {
    /// A loop at `path` cut at `starts`. Starts are sorted, deduplicated,
    /// kept below `frames` and capped at the slice limit; an empty list
    /// becomes one slice at frame 0.
    pub fn new(path: &Path, sample_rate: u32, frames: u64, starts: &[u64]) -> Self {
        let mut starts: Vec<u64> = starts
            .iter()
            .copied()
            .filter(|start| *start < frames)
            .collect();
        starts.sort_unstable();
        starts.dedup();
        starts.truncate(MAX_SLICES);
        if starts.is_empty() {
            starts.push(0);
        }
        Self {
            version: BLOB_VERSION,
            path: reference(path),
            sample_rate,
            frames,
            starts,
        }
    }

    /// This loop cut at other `starts`.
    pub fn with_starts(&self, starts: &[u64]) -> Self {
        let mut cut = Self::new(Path::new(&self.path), self.sample_rate, self.frames, starts);
        cut.path.clone_from(&self.path);
        cut
    }

    /// The loop file with a `pack:/` reference resolved, or `None` when the
    /// pack file is missing.
    pub fn file(&self) -> Option<PathBuf> {
        sample_file(&StateBlob(self.path.as_bytes().to_vec()))
    }

    /// The loop saved in `blob`, or `None` for an empty or unreadable blob.
    pub fn from_blob(blob: &StateBlob) -> Option<Self> {
        let parsed: Self = serde_json::from_slice(&blob.0).ok()?;
        (parsed.sample_rate > 0 && parsed.frames > 0 && !parsed.starts.is_empty()).then_some(parsed)
    }

    /// The JSON blob for this loop.
    pub fn blob(&self) -> StateBlob {
        // Serializing plain strings and integers cannot fail.
        StateBlob(serde_json::to_vec(self).unwrap_or_default())
    }

    /// First frame after slice `index`.
    pub fn slice_end(&self, index: usize) -> u64 {
        self.starts.get(index + 1).copied().unwrap_or(self.frames)
    }

    /// The loop's file name, for display.
    pub fn file_name(&self) -> String {
        Path::new(&self.path).file_name().map_or_else(
            || self.path.clone(),
            |name| name.to_string_lossy().into_owned(),
        )
    }
}

/// Which slice of `old` each slice of `new` takes its settings from. One
/// moved marker keeps every slice in its place. Otherwise a slice follows
/// the old slice its start falls in, so both halves of a split keep the
/// settings and a removed slice takes its own away.
pub fn slice_sources(old: &[u64], new: &[u64]) -> Vec<usize> {
    let moved = old.iter().zip(new).filter(|(a, b)| a != b).count();
    if old.len() == new.len() && moved <= 1 {
        return (0..new.len()).collect();
    }
    new.iter()
        .map(|start| old.partition_point(|at| at <= start).saturating_sub(1))
        .collect()
}
