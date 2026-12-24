//! Piano roll view identities, scale metrics and menu labels.

use studio_core::{NoteDirection, QuantizeParts};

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
/// Opacity of the repeats of a looped channel's notes.
pub(crate) const REPEAT_ALPHA: f32 = 0.35;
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

pub(crate) const QUANTIZE_PARTS_MENU: &str = "Quantize times";
pub(crate) const QUANTIZE_PARTS: [(QuantizeParts, &str); 4] = [
    (QuantizeParts::Start, "Start times"),
    (QuantizeParts::End, "End times"),
    (QuantizeParts::Length, "Durations"),
    (QuantizeParts::StartEnd, "Start and end times"),
];
pub(crate) const SWING_MENU: &str = "Quantize swing";
pub(crate) const SWING_PRESETS: [u8; 5] = [0, 25, 50, 75, 100];
pub(crate) const HUMANIZE_PAN_MENU: &str = "Humanize pan";
pub(crate) const HUMANIZE_FINE_MENU: &str = "Humanize fine pitch";
pub(crate) const DEFAULT_HUMANIZE_PAN: u8 = 0;
pub(crate) const DEFAULT_HUMANIZE_FINE: u8 = 0;

pub(crate) const CHOP_PATTERN_ITEM: &str = "Chop to 3-3-2";
/// Grid cells per piece of the patterned chop, FL's dotted 3-3-2 figure.
pub(crate) const CHOP_PATTERN_CELLS: [u64; 3] = [3, 3, 2];

pub(crate) const STRUM_TIME_MENU: &str = "Strum time";
/// Delay of the last chord note, in ticks (24 is one step).
pub(crate) const STRUM_TIME_PRESETS: [u64; 5] = [6, 12, 24, 48, 96];
pub(crate) const DEFAULT_STRUM_TIME: u64 = 24;
pub(crate) const STRUM_TIME_UNIT: &str = "ticks";
pub(crate) const STRUM_TENSION_MENU: &str = "Strum tension";
pub(crate) const STRUM_VELOCITY_MENU: &str = "Strum velocity";
/// Signed percent presets for strum tension and velocity.
pub(crate) const SIGNED_PRESETS: [i8; 5] = [-100, -50, 0, 50, 100];
pub(crate) const STRUM_DOWN_ITEM: &str = "Strum downward";

pub(crate) const ARP_ITEM: &str = "Arpeggiate";
pub(crate) const ARP_LABEL: &str = "Arpeggiate notes";
pub(crate) const ARP_DIRECTION_MENU: &str = "Arpeggio direction";
pub(crate) const ARP_DIRECTIONS: [(NoteDirection, &str); 4] = [
    (NoteDirection::Up, "Up"),
    (NoteDirection::Down, "Down"),
    (NoteDirection::UpDown, "Up and down"),
    (NoteDirection::DownUp, "Down and up"),
];
pub(crate) const ARP_OCTAVES_MENU: &str = "Arpeggio octaves";
pub(crate) const DEFAULT_ARP_OCTAVES: u8 = 1;
/// Arpeggio note length, in percent of the grid cell.
pub(crate) const ARP_GATE: u8 = 80;

pub(crate) const LEGATO_ITEM: &str = "Legato";
pub(crate) const LEGATO_LABEL: &str = "Legato notes";
pub(crate) const FLIP_TIME_ITEM: &str = "Flip horizontally";
pub(crate) const FLIP_PITCH_ITEM: &str = "Flip vertically";
pub(crate) const FLIP_LABEL: &str = "Flip notes";
pub(crate) const SCALE_SNAP_ITEM: &str = "Snap notes to scale now";
pub(crate) const SCALE_SNAP_LABEL: &str = "Snap notes to scale";

pub(crate) const LIMIT_ITEM: &str = "Limit";
pub(crate) const LIMIT_LABEL: &str = "Limit notes";
pub(crate) const LIMIT_KEYS_MENU: &str = "Limit key range";
/// Octaves a key limit spans.
pub(crate) const LIMIT_OCTAVES: u8 = 2;
/// First octave (as the keyboard names it) of the key limit presets.
pub(crate) const LIMIT_OCTAVE_PRESETS: [u8; 5] = [1, 2, 3, 4, 5];
pub(crate) const DEFAULT_LIMIT_OCTAVE: u8 = 3;
pub(crate) const LIMIT_VELOCITY_MENU: &str = "Limit velocity";
/// Velocity ranges in percent; the full range leaves velocities alone.
pub(crate) const LIMIT_VELOCITY_PRESETS: [(u8, u8); 4] = [(0, 100), (25, 100), (50, 100), (25, 75)];

pub(crate) const SELECT_MENU: &str = "Select";
pub(crate) const SELECT_KEYS_ITEM: &str = "Same keys as selection";
pub(crate) const SELECT_VELOCITY_ITEM: &str = "Velocity range of selection";
pub(crate) const SELECT_ODD_ITEM: &str = "Odd notes";
pub(crate) const SELECT_EVEN_ITEM: &str = "Even notes";
pub(crate) const GROUP_ITEM: &str = "Group";
pub(crate) const UNGROUP_ITEM: &str = "Ungroup";
pub(crate) const GROUP_LABEL: &str = "Group notes";
pub(crate) const UNGROUP_LABEL: &str = "Ungroup notes";

pub(crate) const LANE_VELOCITY_LABEL: &str = "Velocity";
pub(crate) const LANE_PAN_LABEL: &str = "Pan";
pub(crate) const LANE_RELEASE_LABEL: &str = "Release";
pub(crate) const LANE_MOD_X_LABEL: &str = "Mod X";
pub(crate) const LANE_MOD_Y_LABEL: &str = "Mod Y";
pub(crate) const LANE_FINE_PITCH_LABEL: &str = "Fine pitch";
pub(crate) const LANE_NOTE_BEND_LABEL: &str = "Note bend";
pub(crate) const LANE_NOTE_PRESSURE_LABEL: &str = "Note pressure";
pub(crate) const LANE_NOTE_SLIDE_LABEL: &str = "Note slide";
/// Semitones the bend curve lane can span up and down.
pub(crate) const CURVE_BEND_SPANS: [f32; 3] = [12.0, 48.0, 96.0];
pub(crate) const CURVE_LINE_WIDTH: f32 = 1.5;
/// Side of the square on each curve point.
pub(crate) const CURVE_POINT_SIZE: f32 = 5.0;
/// Alpha of the line under a note without a curve.
pub(crate) const CURVE_BASE_ALPHA: f32 = 0.35;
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
pub(crate) const SLIDE_TOOLTIP: &str = "Draw slide notes";
pub(crate) const PORTA_BUTTON_ID: &str = "piano-porta";
pub(crate) const PORTA_TOOLTIP: &str = "Draw portamento notes";

pub(crate) const COLOR_BUTTON_ID: &str = "piano-color";
pub(crate) const COLOR_TOOLTIP: &str = "Note color group";
pub(crate) const COLOR_ITEM_PREFIX: &str = "Color";
/// Hue turn between neighbouring note color groups, as a share of the wheel.
pub(crate) const COLOR_GROUP_HUE_STEP: f32 = 1.0 / 16.0;
/// Size of the color group swatch over the keyboard, and its place in the
/// corner left of the ruler.
pub(crate) const COLOR_SWATCH_WIDTH: f32 = 68.0;
pub(crate) const COLOR_SWATCH_HEIGHT: f32 = 16.0;
pub(crate) const COLOR_SWATCH_LEFT: f32 = 7.0;
pub(crate) const COLOR_SWATCH_TOP: f32 = 4.0;
/// Height of the event lane's target button.
pub(crate) const LANE_TARGET_HEIGHT: f32 = 20.0;
/// Corner radius of a note.
pub(crate) const NOTE_CORNER: f32 = 2.0;

/// Share of the note height the slide triangle covers.
pub(crate) const SLIDE_MARK_SHARE: f32 = 0.8;
/// Width of the portamento flag, in pixels.
pub(crate) const PORTA_FLAG_WIDTH: f32 = 4.0;
/// Narrowest note that shows a slide or portamento mark.
pub(crate) const GLIDE_MARK_MIN_WIDTH: f32 = 6.0;
/// Narrowest note that shows its key name, as FL labels wide notes.
pub(crate) const NOTE_LABEL_MIN_WIDTH: f32 = 26.0;
