//! Waveform types.

use std::ops::Range;
use std::sync::Arc;

use gpui::{ElementId, Hsla, IntoElement};
use studio_core::WaveformPeaks;

/// Draws min and max peaks.
#[derive(IntoElement)]
#[allow(dead_code, reason = "STUB(B): read by the real component")]
pub struct Waveform {
    pub(crate) id: ElementId,
    pub(crate) peaks: Arc<WaveformPeaks>,
    pub(crate) frames: Option<Range<usize>>,
    pub(crate) color: Option<Hsla>,
}

impl Waveform {
    /// A view of the whole sample.
    pub fn new(id: impl Into<ElementId>, peaks: Arc<WaveformPeaks>) -> Self {
        Self {
            id: id.into(),
            peaks,
            frames: None,
            color: None,
        }
    }

    /// Limits the view to a frame range.
    pub fn frames(mut self, frames: Range<usize>) -> Self {
        self.frames = Some(frames);
        self
    }

    /// Overrides the theme color.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}
