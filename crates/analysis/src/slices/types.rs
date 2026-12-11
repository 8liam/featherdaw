//! Slicing modes and results.

/// How a loop is cut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SliceMode {
    /// One slice per detected transient.
    Onsets,
    /// `slices` equal parts, at least one.
    Grid {
        /// Number of parts.
        slices: u32,
    },
}

/// Where a loop's slices start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SlicePoints {
    /// Frames per second of the decoded loop.
    pub sample_rate: u32,
    /// Length of the loop in frames.
    pub frames: u64,
    /// First frame of each slice, ascending, each below `frames`. Never empty.
    pub starts: Vec<u64>,
}
