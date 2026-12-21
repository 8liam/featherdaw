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
    /// A playhead line at this `x`, 0 to 1.
    pub(crate) marker: Option<f32>,
}

impl CurveView {
    /// A plot of `points`.
    pub fn new(points: Vec<[f32; 2]>) -> Self {
        Self {
            points,
            backdrop: Vec::new(),
            width: None,
            height: None,
            marker: None,
        }
    }

    /// A playhead line at `x` 0 to 1, or none.
    pub fn marker(mut self, x: Option<f32>) -> Self {
        self.marker = x;
        self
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

    /// Height; the default is the theme's.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }
}
