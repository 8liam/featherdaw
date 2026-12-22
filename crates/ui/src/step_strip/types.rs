//! Step strip types.

use gpui::{IntoElement, Pixels};

use crate::theme::ThemeColors;

/// One step of a step strip.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct StripStep {
    /// Bar height, 0 to 1.
    pub level: f32,
    /// The step plays.
    pub on: bool,
    /// The step is accented.
    pub accent: bool,
    /// The step slides into the next.
    pub slide: bool,
    /// The step is inside the pattern length.
    pub active: bool,
}

/// A row of sequencer steps: a bar per step at its level, lit when it plays,
/// with accent dots and slide ties.
#[derive(IntoElement)]
pub struct StepStrip {
    pub(crate) steps: Vec<StripStep>,
    pub(crate) width: Option<Pixels>,
    pub(crate) height: Option<Pixels>,
    pub(crate) colors: Option<ThemeColors>,
}

impl StepStrip {
    /// A strip of `steps`.
    pub fn new(steps: Vec<StripStep>) -> Self {
        Self {
            steps,
            width: None,
            height: None,
            colors: None,
        }
    }

    /// Colors to draw in; the default is the theme's. An editor with an
    /// accent of its own passes [`ThemeColors::with_accent`].
    pub fn colors(mut self, colors: ThemeColors) -> Self {
        self.colors = Some(colors);
        self
    }

    /// Width; the default fills the parent.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Height; the default is the strip's own.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }
}
