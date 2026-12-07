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
#[allow(dead_code, reason = "STUB(B): read by the real component")]
pub struct Meter {
    pub(crate) id: ElementId,
    pub(crate) peak: StereoPeak,
    pub(crate) orientation: Orientation,
    pub(crate) length: Option<Pixels>,
}

impl Meter {
    /// A meter showing `peak`.
    pub fn new(id: impl Into<ElementId>, peak: StereoPeak) -> Self {
        Self {
            id: id.into(),
            peak,
            orientation: Orientation::default(),
            length: None,
        }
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
