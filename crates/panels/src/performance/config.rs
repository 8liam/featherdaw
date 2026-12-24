//! Launch grid constants and strings.

use studio_core::{LaunchMode, LaunchQuantize};

/// Width of a track column.
pub(super) const COLUMN_WIDTH: f32 = 96.0;
/// Width of the scene buttons.
pub(super) const SCENE_WIDTH: f32 = 72.0;
/// Height of the track names.
pub(super) const TRACK_HEIGHT: f32 = 22.0;
/// Height of a slot.
pub(super) const SLOT_HEIGHT: f32 = 38.0;
/// Height of the stop buttons.
pub(super) const STOP_HEIGHT: f32 = 26.0;
/// Space between cells.
pub(super) const GAP: f32 = 3.0;
/// Space around the grid.
pub(super) const PADDING: f32 = 6.0;
/// Space inside a cell.
pub(super) const CELL_PADDING: f32 = 5.0;
/// Corner radius of a cell.
pub(super) const CORNER: f32 = 2.0;
/// Outline of a cell. It shows what plays and what waits.
pub(super) const OUTLINE: f32 = 2.0;
/// Height of the loop progress bar.
pub(super) const PROGRESS_HEIGHT: f32 = 4.0;
/// Text size of clip names.
pub(super) const NAME_SIZE: f32 = 11.0;
/// Text size of the mode and MIDI key.
pub(super) const DETAIL_SIZE: f32 = 9.0;
/// Glyph size in the grid.
pub(super) const GLYPH_SIZE: f32 = 10.0;
/// Opacity of the slots while performance mode is off.
pub(super) const OFF_OPACITY: f32 = 0.55;
/// Columns drawn before the panel knows its width.
pub(super) const FIRST_COLUMNS: usize = 16;
/// Tallest pattern or audio clip list.
pub(super) const LIST_HEIGHT: f32 = 320.0;

/// Title bar button height.
pub(super) const HEADER_BUTTON_SIZE: f32 = 20.0;
/// Title bar glyph size.
pub(super) const HEADER_GLYPH_SIZE: f32 = 12.0;

pub(super) const KEY_CONTEXT: &str = "Performance";
pub(super) const POWER: &str = "Performance mode";
pub(super) const POWER_HINT: &str = "Play launched clips instead of the pattern or song";
pub(super) const QUANTIZE_HINT: &str = "When launches start and stop";
pub(super) const RECORD: &str = "Record";
pub(super) const RECORD_HINT: &str = "Record launches into the playlist";
pub(super) const SCENE: &str = "Scene";
pub(super) const SCENE_HINT: &str = "Launch every slot in this row";
pub(super) const STOP_ALL: &str = "Stop all";
pub(super) const STOP_TRACK_HINT: &str = "Stop this track";
pub(super) const EMPTY_HINT: &str = "Click to add the selected pattern, right-click for more";
pub(super) const SLOT_HINT: &str = "Click to launch, right-click to change";
pub(super) const STOP_SLOT: &str = "Stop";
pub(super) const MISSING: &str = "Missing";
pub(super) const OFF_HINT: &str = "Turn on Performance mode in the title bar to launch clips.";
pub(super) const NO_ENGINE_HINT: &str = "Audio is not running, so nothing was launched.";

pub(super) const MENU_PATTERN: &str = "Pattern";
pub(super) const MENU_AUDIO: &str = "Audio clip";
pub(super) const MENU_STOP: &str = "Stop slot";
pub(super) const MENU_MODE: &str = "Mode";
pub(super) const MENU_LEARN: &str = "Learn MIDI key";
pub(super) const MENU_FORGET: &str = "Clear MIDI key";
pub(super) const MENU_CLEAR: &str = "Clear slot";

/// Launch grids and their labels, in the order shown.
pub(super) const QUANTIZE_LABELS: [(LaunchQuantize, &str); 5] = [
    (LaunchQuantize::Off, "No quantize"),
    (LaunchQuantize::Beat, "Beat"),
    (LaunchQuantize::Bar, "Bar"),
    (LaunchQuantize::TwoBars, "2 bars"),
    (LaunchQuantize::FourBars, "4 bars"),
];
/// Slot modes and their labels, in the order shown.
pub(super) const MODE_LABELS: [(LaunchMode, &str); 3] = [
    (LaunchMode::Trigger, "Trigger"),
    (LaunchMode::Gate, "Gate"),
    (LaunchMode::Toggle, "Toggle"),
];
