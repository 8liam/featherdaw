//! Sample view types.

use std::sync::Arc;

use gpui::{IntoElement, Pixels};

use super::config::INSET;
use crate::theme::ThemeColors;

/// A sample's peak overview with the stretch that plays, a loop mark and a
/// highlighted region.
#[derive(IntoElement)]
pub struct SampleView {
    pub(crate) peaks: Arc<[f32]>,
    pub(crate) start: f32,
    pub(crate) end: f32,
    pub(crate) looped: bool,
    pub(crate) reversed: bool,
    pub(crate) region: Option<[f32; 2]>,
    pub(crate) markers: Vec<f32>,
    pub(crate) width: Option<Pixels>,
    pub(crate) height: Option<Pixels>,
    /// Grow to the parent's height.
    pub(crate) fill: bool,
    pub(crate) colors: Option<ThemeColors>,
}

impl SampleView {
    /// Pixels between the view's edge and the picture, on every side.
    pub const INSET: f32 = INSET;

    /// An overview of `peaks`, levels 0 to 1 oldest first.
    pub fn new(peaks: Arc<[f32]>) -> Self {
        Self {
            peaks,
            start: 0.0,
            end: 1.0,
            looped: false,
            reversed: false,
            region: None,
            markers: Vec::new(),
            width: None,
            height: None,
            fill: false,
            colors: None,
        }
    }

    /// Colors to draw in; the default is the theme's. An editor with an
    /// accent of its own passes [`ThemeColors::with_accent`].
    pub fn colors(mut self, colors: ThemeColors) -> Self {
        self.colors = Some(colors);
        self
    }

    /// The stretch that plays, as shares of the length.
    pub fn span(mut self, start: f32, end: f32) -> Self {
        self.start = start.clamp(0.0, 1.0);
        self.end = end.clamp(self.start, 1.0);
        self
    }

    /// Marks the stretch as looping.
    pub fn looped(mut self, looped: bool) -> Self {
        self.looped = looped;
        self
    }

    /// Marks playback as reversed.
    pub fn reversed(mut self, reversed: bool) -> Self {
        self.reversed = reversed;
        self
    }

    /// Highlights a stretch, as shares of the length.
    pub fn region(mut self, region: Option<[f32; 2]>) -> Self {
        self.region = region;
        self
    }

    /// Draws a line at each share of the length, such as a slice start.
    pub fn markers(mut self, markers: Vec<f32>) -> Self {
        self.markers = markers;
        self
    }

    /// Width; the default fills the parent.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Height; the default is the view's own.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Grows to its parent's height, never below its own.
    pub fn fill_height(mut self) -> Self {
        self.fill = true;
        self
    }
}
