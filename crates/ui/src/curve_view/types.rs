//! Curve view types.

use gpui::{IntoElement, Pixels};

/// A filled line through points with `x` and `y` in 0 to 1, `y` up.
#[derive(IntoElement)]
pub struct CurveView {
    pub(crate) points: Vec<[f32; 2]>,
    /// A muted area drawn behind the curve, such as a live spectrum.
    pub(crate) backdrop: Vec<[f32; 2]>,
    pub(crate) width: Option<Pixels>,
    pub(crate) height: Option<Pixels>,
    /// Fill toward a centre line at `y` 0.5 instead of the bottom.
    pub(crate) bipolar: bool,
}

impl CurveView {
    /// A plot of `points`.
    pub fn new(points: Vec<[f32; 2]>) -> Self {
        Self {
            points,
            backdrop: Vec::new(),
            width: None,
            height: None,
            bipolar: false,
        }
    }

    /// Width; the default fills the parent.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// A muted area behind the curve, with the same axes.
    pub fn backdrop(mut self, points: Vec<[f32; 2]>) -> Self {
        self.backdrop = points;
        self
    }

    /// Draws around a centre line at `y` 0.5, for a waveform.
    pub fn bipolar(mut self) -> Self {
        self.bipolar = true;
        self
    }

    /// Height; the default is the theme's.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }
}
