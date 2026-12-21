//! Level bar types.

use gpui::{IntoElement, Pixels};

use crate::meter::Orientation;

/// Where the bar grows from.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BarOrigin {
    /// From the bottom or the left; the value runs 0 to 1.
    #[default]
    Start,
    /// From the top or the right, as gain reduction hangs; 0 to 1.
    End,
    /// From the middle either way; the value runs -1 to 1.
    Centre,
}

/// Which theme colour fills the bar.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BarTone {
    /// The accent.
    #[default]
    Accent,
    /// The meter's safe colour.
    Level,
    /// The meter's hot colour, as for gain taken away.
    Reduction,
}

/// One bar in a track.
#[derive(IntoElement)]
pub struct LevelBar {
    pub(crate) value: f32,
    pub(crate) origin: BarOrigin,
    pub(crate) tone: BarTone,
    pub(crate) orientation: Orientation,
    pub(crate) length: Option<Pixels>,
    pub(crate) thickness: Option<Pixels>,
}

impl LevelBar {
    /// A bar at `value`: 0 to 1, or -1 to 1 from the centre.
    pub fn new(value: f32) -> Self {
        Self {
            value,
            origin: BarOrigin::default(),
            tone: BarTone::default(),
            orientation: Orientation::default(),
            length: None,
            thickness: None,
        }
    }

    /// Where the bar grows from.
    pub fn origin(mut self, origin: BarOrigin) -> Self {
        self.origin = origin;
        self
    }

    /// The fill colour.
    pub fn tone(mut self, tone: BarTone) -> Self {
        self.tone = tone;
        self
    }

    /// Direction the bar grows.
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Length along the growth direction.
    pub fn length(mut self, length: Pixels) -> Self {
        self.length = Some(length);
        self
    }

    /// Size across the growth direction.
    pub fn thickness(mut self, thickness: Pixels) -> Self {
        self.thickness = Some(thickness);
        self
    }
}
