//! Piano roll view identities, scale metrics and menu labels.

pub(crate) const KEY_CONTEXT: &str = "PianoRoll";
pub(crate) const TYPING_CONTEXT: &str = "PianoRoll TypingPiano";

pub(crate) const KEYS_PER_OCTAVE: u8 = 12;
pub(crate) const MAX_KEY: u8 = 127;
pub(crate) const NOTE_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Shade over rows outside the scale.
pub(crate) const SCALE_OUT_ALPHA: f32 = 0.32;
/// Tint over rows on the scale root.
pub(crate) const SCALE_ROOT_ALPHA: f32 = 0.10;

/// Opacity of other channels' notes.
pub(crate) const GHOST_ALPHA: f32 = 0.30;
pub(crate) const GHOST_BUTTON_ID: &str = "piano-ghosts";
pub(crate) const GHOST_LABEL: &str = "Ghosts";
pub(crate) const GHOST_TOOLTIP: &str = "Show other channels' notes in this pattern";

pub(crate) const SCALE_MENU_ID: &str = "piano-scale-menu";
pub(crate) const SCALE_TOOLTIP: &str = "Scale highlight and snap";
pub(crate) const SCALE_SNAP: &str = "Snap notes to scale";
pub(crate) const SCALE_PREFIX: &str = "Scale";
pub(crate) const ROOT_PREFIX: &str = "Root";
pub(crate) const MENU_WIDTH: f32 = 168.0;
