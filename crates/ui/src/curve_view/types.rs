//! Curve view types.

use gpui::{IntoElement, Pixels};

use super::config::GUIDES;

/// How the curve is drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum CurveStroke {
    /// One line through every point, with the area under it filled.
    #[default]
    Filled,
    /// One line through every point, without a fill.
    Line,
    /// Each pair of points is its own segment, such as the stems of taps.
    Segments,
}

/// Guide lines behind the curve, as positions from 0 to 1.
#[derive(Debug, Clone, PartialEq)]
pub struct CurveGrid {
    /// Vertical lines at these `x`.
    pub vertical: Vec<f32>,
    /// Horizontal lines at these `y`.
    pub horizontal: Vec<f32>,
    /// A line from the bottom left to the top right, such as unity gain.
    pub diagonal: bool,
}

impl Default for CurveGrid {
    /// Evenly spaced horizontal guides.
    fn default() -> Self {
        Self {
            vertical: Vec::new(),
            horizontal: (1..=GUIDES)
                .map(|guide| guide as f32 / (GUIDES + 1) as f32)
                .collect(),
            diagonal: false,
        }
    }
}

/// A filled line through points with `x` and `y` in 0 to 1, `y` up.
#[derive(IntoElement)]
pub struct CurveView {
    pub(crate) points: Vec<[f32; 2]>,
    /// A muted area drawn behind the curve, such as a live spectrum.
    pub(crate) backdrop: Vec<[f32; 2]>,
    pub(crate) width: Option<Pixels>,
    pub(crate) height: Option<Pixels>,
    /// Grow to the parent's height.
    pub(crate) fill: bool,
    /// Fill toward a centre line at `y` 0.5 instead of the bottom.
    pub(crate) bipolar: bool,
    pub(crate) grid: CurveGrid,
    pub(crate) stroke: CurveStroke,
    pub(crate) marker: Option<[f32; 2]>,
    /// A playhead line at this `x`, 0 to 1.
    pub(crate) playhead: Option<f32>,
}

impl CurveView {
    /// A plot of `points`.
    pub fn new(points: Vec<[f32; 2]>) -> Self {
        Self {
            points,
            backdrop: Vec::new(),
            width: None,
            height: None,
            fill: false,
            bipolar: false,
            grid: CurveGrid::default(),
            stroke: CurveStroke::default(),
            playhead: None,
            marker: None,
        }
    }

    /// A playhead line at `x` 0 to 1, or none.
    pub fn playhead(mut self, x: Option<f32>) -> Self {
        self.playhead = x;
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

    /// Grows to its parent's height, never below its own.
    pub fn fill_height(mut self) -> Self {
        self.fill = true;
        self
    }

    /// Guide lines; the default is a few horizontal ones.
    pub fn grid(mut self, grid: CurveGrid) -> Self {
        self.grid = grid;
        self
    }

    /// How the curve is drawn; the default is a filled line.
    pub fn stroke(mut self, stroke: CurveStroke) -> Self {
        self.stroke = stroke;
        self
    }

    /// A dot at `[x, y]`, such as a live level on the curve.
    pub fn marker(mut self, at: Option<[f32; 2]>) -> Self {
        self.marker = at;
        self
    }
}
