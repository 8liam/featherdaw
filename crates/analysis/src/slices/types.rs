//! Slicing modes and results.

use super::config::{DEFAULT_SENSITIVITY, MERGE_GAP_SECS};
use crate::types::RootPitch;

/// How a loop is cut.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SliceMode {
    /// One slice per detected transient.
    Onsets(OnsetSlicing),
    /// One slice per syllable or sung note, leaving out the pauses.
    Syllables(OnsetSlicing),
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
    /// Frame after each slice, for slices that stop before the next one.
    /// Empty when every slice runs until the next starts.
    pub ends: Vec<u64>,
    /// Tempo of the beat grid, for beat slicing.
    pub bpm: Option<f64>,
}

/// Part of a sound, `start` up to but not including `end`, in frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SliceSpan {
    /// First frame.
    pub start: u64,
    /// Frame after the last.
    pub end: u64,
}

/// What one part of a sound measures.
#[derive(Debug, Clone, PartialEq)]
pub struct Segment {
    /// Where it is.
    pub span: SliceSpan,
    /// Mean level in dBFS.
    pub rms_dbfs: f32,
    /// Sample peak in dBFS.
    pub peak_dbfs: f32,
    /// Steady pitch, or `None` for noise, silence and parts too short.
    pub pitch: Option<RootPitch>,
}

impl SlicePoints {
    /// Every slice from its first frame to the frame after its last.
    pub fn spans(&self) -> Vec<SliceSpan> {
        self.starts
            .iter()
            .enumerate()
            .map(|(index, start)| SliceSpan {
                start: *start,
                end: self
                    .ends
                    .get(index)
                    .or(self.starts.get(index + 1))
                    .copied()
                    .unwrap_or(self.frames),
            })
            .collect()
    }
}
