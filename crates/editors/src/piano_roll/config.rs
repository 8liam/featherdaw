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

pub(crate) const DEFAULT_QUANTIZE_STRENGTH: u8 = 100;
pub(crate) const DEFAULT_HUMANIZE_TIMING: u8 = 10;
pub(crate) const DEFAULT_HUMANIZE_VELOCITY: u8 = 10;
pub(crate) const PERCENT: u64 = 100;
pub(crate) const STRENGTH_PRESETS: [u8; 5] = [100, 75, 50, 25, 10];
pub(crate) const HUMANIZE_PRESETS: [u8; 5] = [0, 5, 10, 25, 50];

pub(crate) const CHORD_MENU_ID: &str = "piano-chord-menu";
pub(crate) const CHORD_PREFIX: &str = "Chord";
pub(crate) const CHORD_OFF: &str = "Chord off";
pub(crate) const CHORD_TOOLTIP: &str = "Draw tool places this chord";
pub(crate) const CHORD_NONE_ITEM: &str = "Single notes";

pub(crate) const NOTES_MENU_ID: &str = "piano-notes-menu";
pub(crate) const NOTES_LABEL: &str = "Notes";
pub(crate) const NOTES_TOOLTIP: &str = "Quantize, humanize, chop and glue (selection or all)";
pub(crate) const QUANTIZE_ITEM: &str = "Quantize";
pub(crate) const STRENGTH_MENU: &str = "Quantize strength";
pub(crate) const HUMANIZE_ITEM: &str = "Humanize";
pub(crate) const HUMANIZE_TIMING_MENU: &str = "Humanize timing (grid)";
pub(crate) const HUMANIZE_VELOCITY_MENU: &str = "Humanize velocity";
pub(crate) const QUANTIZE_LABEL: &str = "Quantize notes";
pub(crate) const HUMANIZE_LABEL: &str = "Humanize notes";
pub(crate) const CHOP_ITEM: &str = "Chop to grid";
pub(crate) const GLUE_ITEM: &str = "Glue";
pub(crate) const CHOP_LABEL: &str = "Chop notes";
pub(crate) const GLUE_LABEL: &str = "Glue notes";
/// Upper bound on pieces from one chopped note.
pub(crate) const MAX_CHOP_PIECES: u64 = 256;
