//! Piano roll view identities, scale metrics and menu labels.

pub(crate) const KEY_CONTEXT: &str = "PianoRoll";
pub(crate) const TYPING_CONTEXT: &str = "PianoRoll TypingPiano";

pub(crate) const KEYS_PER_OCTAVE: u8 = 12;
pub(crate) const MAX_KEY: u8 = 127;

pub(crate) const PROPERTY_START: &str = "Time (ticks)";
pub(crate) const PROPERTY_LENGTH: &str = "Duration (ticks)";
pub(crate) const PROPERTY_KEY: &str = "Key (MIDI)";
pub(crate) const PROPERTY_VELOCITY: &str = "VEL (0 to 1)";
pub(crate) const PROPERTY_PAN: &str = "PAN (-1 to 1)";
pub(crate) const PROPERTY_RELEASE: &str = "REL (0 to 1)";
pub(crate) const PROPERTY_MOD_X: &str = "MODX (0 to 1)";
pub(crate) const PROPERTY_MOD_Y: &str = "MODY (0 to 1)";
pub(crate) const PROPERTY_GLIDE: &str = "Glide (off, slide, porta)";
pub(crate) const PROPERTY_COLOR: &str = "Color (1 to 16)";
pub(crate) const GLIDE_OFF_TEXT: &str = "off";
pub(crate) const GLIDE_SLIDE_TEXT: &str = "slide";
pub(crate) const GLIDE_PORTA_TEXT: &str = "porta";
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
pub(crate) const GHOST_TOOLTIP: &str = "Ghost notes";

pub(crate) const SCALE_SNAP: &str = "Snap notes to scale";
pub(crate) const SCALE_PREFIX: &str = "Scale";
pub(crate) const ROOT_PREFIX: &str = "Root";

pub(crate) const DEFAULT_QUANTIZE_STRENGTH: u8 = 100;
pub(crate) const DEFAULT_HUMANIZE_TIMING: u8 = 10;
pub(crate) const DEFAULT_HUMANIZE_VELOCITY: u8 = 10;
pub(crate) const PERCENT: u64 = 100;
pub(crate) const STRENGTH_PRESETS: [u8; 5] = [100, 75, 50, 25, 10];
pub(crate) const HUMANIZE_PRESETS: [u8; 5] = [0, 5, 10, 25, 50];

pub(crate) const CHORD_NONE_ITEM: &str = "Single notes";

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
pub(crate) const STRUM_ITEM: &str = "Strum";
pub(crate) const STRUM_LABEL: &str = "Strum notes";
pub(crate) const GROUP_ITEM: &str = "Group";
pub(crate) const UNGROUP_ITEM: &str = "Ungroup";
pub(crate) const GROUP_LABEL: &str = "Group notes";
pub(crate) const UNGROUP_LABEL: &str = "Ungroup notes";
/// Delay between neighbouring chord notes of a strum, in ticks (a quarter step).
pub(crate) const STRUM_STEP_TICKS: u64 = 6;

pub(crate) const LANE_VELOCITY_LABEL: &str = "Velocity";
pub(crate) const LANE_PAN_LABEL: &str = "Pan";
pub(crate) const LANE_RELEASE_LABEL: &str = "Release";
pub(crate) const LANE_MOD_X_LABEL: &str = "Mod X";
pub(crate) const LANE_MOD_Y_LABEL: &str = "Mod Y";
pub(crate) const LANE_FINE_PITCH_LABEL: &str = "Fine pitch";
pub(crate) const LANE_CHANNEL_VOLUME_LABEL: &str = "Channel volume";
pub(crate) const LANE_CHANNEL_PAN_LABEL: &str = "Channel panning";
pub(crate) const LANE_CHANNEL_PITCH_LABEL: &str = "Channel pitch";
/// Undo label of an event lane drag on a channel automation target.
pub(crate) const LANE_AUTOMATION_LABEL: &str = "Edit pattern automation";
pub(crate) const LANE_TARGET_MENU: &str = "Event editor target";
pub(crate) const LANE_TARGET_BUTTON_ID: &str = "piano-lane-target";
pub(crate) const LANE_TARGET_TOOLTIP: &str = "Event editor target";
pub(crate) const LANE_EDIT_LABEL: &str = "Edit note events";

pub(crate) const SLIDE_BUTTON_ID: &str = "piano-slide";
pub(crate) const SLIDE_LABEL: &str = "Slide";
pub(crate) const SLIDE_TOOLTIP: &str = "Draw slide notes";
pub(crate) const PORTA_BUTTON_ID: &str = "piano-porta";
pub(crate) const PORTA_LABEL: &str = "Porta";
pub(crate) const PORTA_TOOLTIP: &str = "Draw portamento notes";

pub(crate) const COLOR_BUTTON_ID: &str = "piano-color";
pub(crate) const COLOR_TOOLTIP: &str = "Note color group";
pub(crate) const COLOR_ITEM_PREFIX: &str = "Color";
/// Hue turn between neighbouring note color groups, as a share of the wheel.
pub(crate) const COLOR_GROUP_HUE_STEP: f32 = 1.0 / 16.0;
/// Side of the color group swatch in the header.
pub(crate) const COLOR_SWATCH_SIZE: f32 = 10.0;

/// Share of the note height the slide triangle covers.
pub(crate) const SLIDE_MARK_SHARE: f32 = 0.8;
/// Width of the portamento flag, in pixels.
pub(crate) const PORTA_FLAG_WIDTH: f32 = 4.0;
/// Narrowest note that shows a slide or portamento mark.
pub(crate) const GLIDE_MARK_MIN_WIDTH: f32 = 6.0;
/// Narrowest note that shows its key name, as FL labels wide notes.
pub(crate) const NOTE_LABEL_MIN_WIDTH: f32 = 26.0;

/// Upper bound on pieces from one chopped note.
pub(crate) const MAX_CHOP_PIECES: u64 = 256;
