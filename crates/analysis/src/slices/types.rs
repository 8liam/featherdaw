//! Slicing modes and results.

use super::config::{DEFAULT_SENSITIVITY, MERGE_GAP_SECS};

/// How a loop is cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliceMode {
    /// One slice per detected transient.
    Onsets(OnsetSlicing),
    /// `slices` equal parts, at least one.
    Grid {
        /// Number of parts.
        slices: u32,
    },
    /// One slice every `beats` beats from the start.
    Beats {
        /// Beats per slice, above 0.
        beats: f64,
        /// How fast the loop runs.
        tempo: BeatTempo,
    },
}

/// Which transients become slices.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OnsetSlicing {
    /// 0 keeps only the strongest hits, 1 also the faintest.
    pub sensitivity: f32,
    /// Shortest slice in seconds, at least `MERGE_GAP_SECS`.
    pub min_length_secs: f64,
}

impl Default for OnsetSlicing {
    fn default() -> Self {
        Self {
            sensitivity: DEFAULT_SENSITIVITY,
            min_length_secs: MERGE_GAP_SECS,
        }
    }
}

/// Where the tempo of a beat grid comes from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BeatTempo {
    /// This many BPM.
    Fixed(f64),
    /// Detected from the loop, or the song's when it has no steady beat.
    Detect {
        /// The song's tempo in BPM.
        song_bpm: f64,
        /// Beats in one of the song's bars.
        beats_per_bar: f64,
    },
}

/// Where a loop's slices start.
#[derive(Debug, Clone, PartialEq)]
pub struct SlicePoints {
    /// Frames per second of the decoded loop.
    pub sample_rate: u32,
    /// Length of the loop in frames.
    pub frames: u64,
    /// First frame of each slice, ascending, each below `frames`. Never empty.
    pub starts: Vec<u64>,
    /// Tempo of the beat grid, for beat slicing.
    pub bpm: Option<f64>,
}
