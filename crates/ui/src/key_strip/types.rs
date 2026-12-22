//! Key strip types.

use gpui::{IntoElement, Pixels};

use crate::theme::ThemeColors;

/// A stretch of piano keyboard with the zones that play shaded and single
/// keys, such as a root key, marked.
#[derive(IntoElement)]
pub struct KeyStrip {
    pub(crate) low: u8,
    pub(crate) high: u8,
    pub(crate) zones: Vec<[u8; 2]>,
    pub(crate) marks: Vec<u8>,
    pub(crate) width: Option<Pixels>,
    pub(crate) height: Option<Pixels>,
    pub(crate) colors: Option<ThemeColors>,
}

impl KeyStrip {
    /// Keys `low` to `high` as MIDI notes, both included.
    pub fn new(low: u8, high: u8) -> Self {
        Self {
            low: low.min(high),
            high: high.max(low),
            zones: Vec::new(),
            marks: Vec::new(),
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

    /// Key ranges that play, both ends included.
    pub fn zones(mut self, zones: Vec<[u8; 2]>) -> Self {
        self.zones = zones;
        self
    }

    /// Single keys to mark.
    pub fn marks(mut self, marks: Vec<u8>) -> Self {
        self.marks = marks;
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

/// Whether MIDI note `key` is a black key.
pub fn is_black_key(key: u8) -> bool {
    matches!(key % 12, 1 | 3 | 6 | 8 | 10)
}
