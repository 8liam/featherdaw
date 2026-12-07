//! Min and max pyramid.

use studio_core::{SampleBuffer, WaveformPeaks};

/// Builds the peak pyramid of a buffer.
pub fn compute_peaks(buffer: &SampleBuffer) -> WaveformPeaks {
    // STUB(A): fill the levels.
    WaveformPeaks {
        frames: buffer.frames,
        channels: buffer.channels,
        levels: Vec::new(),
    }
}
