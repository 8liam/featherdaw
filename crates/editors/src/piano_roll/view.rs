//! Piano roll view state kept with the view, outside the project file.

use super::chord::ChordKind;
use super::config::{
    DEFAULT_HUMANIZE_TIMING, DEFAULT_HUMANIZE_VELOCITY, DEFAULT_QUANTIZE_STRENGTH,
};
use super::scale::Scale;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PianoView {
    pub(crate) scale: Scale,
    /// Whether drawn and moved notes land on scale keys.
    pub(crate) snap_to_scale: bool,
    /// Whether other channels' notes in the pattern show faintly.
    pub(crate) ghosts: bool,
    /// How far quantize moves starts, in percent.
    pub(crate) quantize_strength: u8,
    /// Largest humanize timing shift, in percent of the grid cell.
    pub(crate) humanize_timing: u8,
    /// Largest humanize velocity change, in percent of full scale.
    pub(crate) humanize_velocity: u8,
    /// Chord drawn by the Draw tool, or single notes when `None`.
    pub(crate) chord: Option<ChordKind>,
    /// Seed of the next humanize. It advances after each use.
    pub(crate) seed: u64,
}

impl Default for PianoView {
    fn default() -> Self {
        Self {
            scale: Scale::default(),
            snap_to_scale: false,
            ghosts: true,
            quantize_strength: DEFAULT_QUANTIZE_STRENGTH,
            humanize_timing: DEFAULT_HUMANIZE_TIMING,
            humanize_velocity: DEFAULT_HUMANIZE_VELOCITY,
            chord: None,
            seed: 0,
        }
    }
}

impl PianoView {
    /// The key a drawn or moved note lands on.
    pub(crate) fn place_key(self, key: u8) -> u8 {
        if self.snap_to_scale {
            self.scale.snap(key)
        } else {
            key
        }
    }
}
