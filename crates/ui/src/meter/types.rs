//! Meter types.

use gpui::{ElementId, IntoElement, Pixels};
use studio_core::StereoPeak;

/// Direction the bars grow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Orientation {
    /// Left to right.
    Horizontal,
    /// Bottom to top.
    #[default]
    Vertical,
}

/// A stereo peak meter.
#[derive(IntoElement)]
pub struct Meter {
    pub(crate) id: ElementId,
    pub(crate) peak: StereoPeak,
    pub(crate) orientation: Orientation,
    pub(crate) length: Option<Pixels>,
    /// RMS level, drawn solid over a dimmed peak bar.
    pub(crate) rms: Option<StereoPeak>,
}

impl Meter {
    /// A meter showing `peak`.
    pub fn new(id: impl Into<ElementId>, peak: StereoPeak) -> Self {
        Self {
            id: id.into(),
            peak,
            orientation: Orientation::default(),
            length: None,
            rms: None,
        }
    }

    /// Also shows the RMS level: solid up to it, dimmed from it to the peak.
    pub fn rms(mut self, rms: StereoPeak) -> Self {
        self.rms = Some(rms);
        self
    }

    /// Direction the bars grow.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Length along the growth direction.
    pub fn length(mut self, length: Pixels) -> Self {
        self.length = Some(length);
        self
    }
}
