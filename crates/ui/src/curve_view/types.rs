//! Curve view types.

use gpui::{IntoElement, Pixels};

/// A filled line through points with `x` and `y` in 0 to 1, `y` up.
#[derive(IntoElement)]
pub struct CurveView {
    pub(crate) points: Vec<[f32; 2]>,
    pub(crate) width: Option<Pixels>,
    pub(crate) height: Option<Pixels>,
}

impl CurveView {
    /// A plot of `points`.
    pub fn new(points: Vec<[f32; 2]>) -> Self {
        Self {
            points,
            width: None,
            height: None,
        }
    }

    /// Width; the default fills the parent.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Height; the default is the theme's.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }
}
