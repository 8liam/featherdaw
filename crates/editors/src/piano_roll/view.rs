//! Piano roll view state kept with the view, outside the project file.

use super::scale::Scale;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PianoView {
    pub(crate) scale: Scale,
    /// Whether drawn and moved notes land on scale keys.
    pub(crate) snap_to_scale: bool,
    /// Whether other channels' notes in the pattern show faintly.
    pub(crate) ghosts: bool,
}

impl Default for PianoView {
    fn default() -> Self {
        Self {
            scale: Scale::default(),
            snap_to_scale: false,
            ghosts: true,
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
