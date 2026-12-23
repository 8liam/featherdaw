//! Toolbar labels and layout constants.

use std::time::Duration;

use studio_core::{PanelKind, Snap};
use studio_ui::FlIcon;

pub(crate) const KEY_CONTEXT: &str = "Toolbar";
/// Name a screen reader speaks for the panel.
pub(crate) const PANEL_LABEL: &str = "Toolbar";

// Layout. Two rows like FL's default toolbar.
pub(crate) const ROW_HEIGHT: f32 = 32.0;
pub(crate) const ROW_GAP: f32 = 10.0;
pub(crate) const TOOLBAR_PADDING: f32 = 5.0;
/// Space between a group and one that belongs to it.
pub(crate) const NEAR_GAP: f32 = 3.0;
/// Space between raised buttons. With their width the pitch is 34.
pub(crate) const BUTTON_GAP: f32 = 4.0;
/// Space between panels of a row.
pub(crate) const PANEL_GAP: f32 = 7.0;
/// Space around the parts of a row that differ in kind.
pub(crate) const WIDE_GAP: f32 = 8.0;
/// Space between the parts inside one panel.
pub(crate) const INNER_GAP: f32 = 1.0;
/// A raised button. Matches the face of `studio_ui::ToolButton`.
pub(crate) const BUTTON_WIDTH: f32 = 30.0;
pub(crate) const BUTTON_CORNER: f32 = 4.0;
/// The hint panel above and the menu words below share this width.
pub(crate) const LEFT_PANEL_WIDTH: f32 = 387.0;
/// The left column gives way to the buttons down to this width.
pub(crate) const LEFT_PANEL_MIN_WIDTH: f32 = 120.0;
/// Switch, play and stop. The time signature below has the same column.
pub(crate) const TRANSPORT_WIDTH: f32 = 105.0;
/// Recording buttons in a row, above the typing keyboard, step editing and snap.
const RECORDING_BUTTONS: f32 = 4.0;
/// Undo, redo, save and export.
const FILE_BUTTONS: f32 = 4.0;
/// The first row right of the left column. It is the longer of the two.
pub(crate) const FIXED_WIDTH: f32 = PANEL_GAP
    + TRANSPORT_WIDTH
    + NEAR_GAP
    + BUTTON_WIDTH
    + NEAR_GAP
    + TEMPO_WIDTH
    + WIDE_GAP
    + buttons_width(RECORDING_BUTTONS)
    + PANEL_GAP
    + TIME_PANEL_WIDTH
    + PANEL_GAP
    + MONITOR_WIDTH
    + PANEL_GAP
    + CPU_WIDTH
    + PANEL_GAP
    + buttons_width(FILE_BUTTONS);

/// Width of `count` raised buttons side by side.
pub(crate) const fn buttons_width(count: f32) -> f32 {
    count * BUTTON_WIDTH + (count - 1.0) * BUTTON_GAP
}

// Menu words.
pub(crate) const MENU_WORD_GAP: f32 = 7.0;
/// Space left and right of a word inside its button.
pub(crate) const MENU_WORD_PADDING: f32 = 4.0;
pub(crate) const MENU_WORD_TEXT: f32 = 12.0;
/// Replaces the words in a narrow window. Its menus hold the same items.
pub(crate) const MENU_BUTTON: &str = "Menu";
pub(crate) const MENU_BUTTON_HINT: &str = "Main menu";
pub(crate) const RECESS_CORNER: f32 = 5.0;
pub(crate) const MENU_HEIGHT: f32 = 320.0;
pub(crate) const UNAVAILABLE: &str = "Not available yet";

/// A toolbar button: element id, glyph and tooltip.
pub(crate) type ButtonSpec = (&'static str, FlIcon, &'static str);

// Recording panel.
pub(crate) const METRONOME: ButtonSpec = ("metronome", FlIcon::Metronome, "Metronome");
pub(crate) const WAIT_FOR_INPUT: ButtonSpec =
    ("wait-for-input", FlIcon::WaitForInput, "Wait for input");
pub(crate) const COUNT_IN: ButtonSpec = ("count-in", FlIcon::CountIn, "Count-in");
pub(crate) const STEP_EDIT: ButtonSpec = ("step-edit", FlIcon::StepEdit, "Step editing");
pub(crate) const BLEND: ButtonSpec = ("blend", FlIcon::BlendRecord, "Blend recording");
pub(crate) const TYPING_KEYBOARD: ButtonSpec = (
    "typing-keyboard",
    FlIcon::TypingKeyboard,
    "Typing keyboard to piano",
);

// Undo, save and render.
pub(crate) const UNDO: ButtonSpec = ("undo", FlIcon::Undo, "Undo / redo");
pub(crate) const REDO: ButtonSpec = ("redo", FlIcon::Redo, "Redo");
pub(crate) const SAVE: ButtonSpec = ("save", FlIcon::Save, "Save");
pub(crate) const RENDER: ButtonSpec = ("render", FlIcon::Render, "Export WAV");

// Transport.
/// What a screen reader says for the play mode and the tempo digits.
pub(crate) const PATTERN_MODE_VALUE: &str = "Pattern mode";
pub(crate) const SONG_MODE_VALUE: &str = "Song mode";
pub(crate) const TEMPO_LABEL: &str = "Tempo";
pub(crate) const TEMPO_FRACTION_LABEL: &str = "Tempo thousandths";
pub(crate) const PLAY_MODE_HINT: &str = "Pattern / song mode";
pub(crate) const PLAY_MODE_WIDTH: f32 = 36.0;
/// Play and stop sit in the middle of cells this wide.
pub(crate) const TRANSPORT_BUTTON_WIDTH: f32 = 33.0;
/// Square size of the PAT and SONG glyphs, one per half of the switch.
pub(crate) const PLAY_MODE_GLYPH: f32 = 12.0;
pub(crate) const PLAY: ButtonSpec = ("play", FlIcon::Play, "Play");
pub(crate) const PAUSE: ButtonSpec = ("play", FlIcon::Pause, "Pause");
pub(crate) const STOP: ButtonSpec = ("stop", FlIcon::Stop, "Stop");
/// Clicks that make a double-click on Stop.
pub(crate) const DOUBLE_CLICK: usize = 2;
pub(crate) const RECORD_ID: &str = "record";
pub(crate) const RECORD_HINT: &str = "Arm recording";

// Time panel.
/// Bar, beat and tick. FL shows B:S:T when its middle digits count steps.
pub(crate) const BARS_LABEL: &str = "B:B:T";
pub(crate) const TIME_LABEL: &str = "M:S:CS";
pub(crate) const TIME_PANEL_HINT: &str = "Song position";
/// Fits `001:01:000` and `0:00.00`.
pub(crate) const POSITION_CHARS: usize = 10;
pub(crate) const TIME_PANEL_WIDTH: f32 = 130.0;
/// From the corner of the time panel to its unit label.
pub(crate) const TIME_LABEL_INSET: f32 = 4.0;
pub(crate) const TIME_LABEL_TEXT: f32 = 8.0;
/// Song time shows hundredths of a second.
pub(crate) const TIME_PRECISION: u64 = 100;
pub(crate) const SECONDS_PER_MINUTE: u64 = 60;

// Output monitor.
pub(crate) const MONITOR_WIDTH: f32 = 120.0;
pub(crate) const MONITOR_HINT: &str = "Master output peak, left and right";
pub(crate) const MONITOR_BAR_LENGTH: f32 = 108.0;

// CPU panel.
pub(crate) const CPU_REFRESH: Duration = Duration::from_millis(250);
pub(crate) const CPU_WIDTH: f32 = 96.0;
pub(crate) const CPU_HINT: &str = "Audio CPU load";
/// Follows the underrun count in the CPU panel.
pub(crate) const XRUN_LABEL: &str = "xr";
/// Follows the underrun count in the CPU panel's tooltip.
pub(crate) const XRUN_HINT: &str =
    "underruns since start. A larger audio buffer in the settings helps.";
/// Highest underrun count the CPU panel has room for.
pub(crate) const XRUN_SHOWN_MAX: u32 = 99;
pub(crate) const CPU_BAR_HEIGHT: f32 = 3.0;
pub(crate) const CPU_LINE_HEIGHT: f32 = 14.0;
/// Space left and right of the CPU panel's text and graph.
pub(crate) const CPU_PADDING: f32 = 5.0;
/// Samples kept for the scrolling CPU graph.
pub(crate) const CPU_HISTORY: usize = 24;
pub(crate) const CPU_GRAPH_HEIGHT: f32 = 6.0;
pub(crate) const PERCENT: f32 = 100.0;
/// Square size of the CPU glyph before the percentage.
pub(crate) const CPU_GLYPH: f32 = 10.0;

// Tempo and time signature.
/// Both tempo controls in one recess.
pub(crate) const TEMPO_WIDTH: f32 = 71.0;
/// Whole beats up to 522 with their point.
pub(crate) const TEMPO_WHOLE_CHARS: usize = 4;
pub(crate) const TEMPO_FRACTION_CHARS: usize = 3;
pub(crate) const TIME_SIGNATURE_WIDTH: f32 = 84.0;
pub(crate) const TEMPO_PRECISION: i64 = 1_000;
pub(crate) const TAP: ButtonSpec = ("tempo-tap", FlIcon::TempoTap, "Tap tempo");
pub(crate) const TAP_ITEM: &str = "Tap";
/// A longer gap between taps starts a new count.
pub(crate) const TAP_TIMEOUT: Duration = Duration::from_secs(2);
/// Taps kept for the average.
pub(crate) const TAP_HISTORY: usize = 8;
/// Taps needed before a tempo is set.
pub(crate) const TAP_MIN: usize = 2;
pub(crate) const SECONDS_PER_MINUTE_F64: f64 = 60.0;
/// Hint after a tap, before the tempo.
pub(crate) const TAP_HINT_PREFIX: &str = "Tapped tempo: ";
/// Tempos offered on right-click, in beats per minute.
pub(crate) const TEMPO_PRESETS: [u16; 8] = [70, 85, 90, 100, 120, 128, 140, 174];
/// Text of a preset item, after the tempo.
pub(crate) const TEMPO_PRESET_SUFFIX: &str = " BPM";
pub(crate) const TIME_SIGNATURE_SEPARATOR: &str = "/";
pub(crate) const NUMERATOR_HINT: &str = "Beats per bar";
pub(crate) const DENOMINATOR_HINT: &str = "Beat unit";
/// Common signatures offered on right-click, as `numerator/denominator`.
pub(crate) const TIME_SIGNATURE_PRESETS: [&str; 8] =
    ["2/4", "3/4", "4/4", "5/4", "6/8", "7/8", "9/8", "12/8"];

// Snap.
pub(crate) const SNAP_WIDTH: f32 = 74.0;
pub(crate) const SNAP_HEIGHT: f32 = 24.0;
pub(crate) const SNAP_HINT: &str = "Global snap";
pub(crate) const MAGNET: ButtonSpec = ("snap-toggle", FlIcon::Magnet, "Toggle snap");
pub(crate) const SNAP_OPTIONS: [(Snap, &str); 7] = [
    (Snap::None, "(none)"),
    (Snap::Line, "Line"),
    (Snap::QuarterStep, "1/4 step"),
    (Snap::HalfStep, "1/2 step"),
    (Snap::Step, "Step"),
    (Snap::Beat, "Beat"),
    (Snap::Bar, "Bar"),
];

// Pattern selector.
pub(crate) const NO_PATTERN: &str = "No pattern";
pub(crate) const PATTERN_WIDTH: f32 = 100.0;
pub(crate) const PATTERN_MENU_WIDTH: f32 = 16.0;
pub(crate) const PATTERN_ADD_WIDTH: f32 = 20.0;
pub(crate) const PATTERN_HINT: &str = "Select pattern";
pub(crate) const PATTERN_MENU_HINT: &str = "Pattern options";
pub(crate) const PATTERN_ADD_HINT: &str = "Next empty pattern";
pub(crate) const PATTERN_NEXT: &str = "Next pattern";
pub(crate) const PATTERN_PREVIOUS: &str = "Previous pattern";
pub(crate) const PATTERN_CLONE: &str = "Clone pattern";
pub(crate) const PATTERN_RENAME: &str = "Rename pattern…";
pub(crate) const PATTERN_FIRST_EMPTY: &str = "Find first empty";
pub(crate) const PATTERN_INSERT: &str = "Insert one";
pub(crate) const PATTERN_DELETE: &str = "Delete";
pub(crate) const PATTERN_MOVE_UP: &str = "Move up";
pub(crate) const PATTERN_MOVE_DOWN: &str = "Move down";

// Window buttons in FL order.
pub(crate) type WindowSpec = (PanelKind, FlIcon, &'static str);
pub(crate) const PLAYLIST: WindowSpec = (PanelKind::Playlist, FlIcon::Playlist, "Playlist");
pub(crate) const CHANNEL_RACK: WindowSpec =
    (PanelKind::ChannelRack, FlIcon::ChannelRack, "Channel rack");
pub(crate) const PIANO_ROLL: WindowSpec = (PanelKind::PianoRoll, FlIcon::PianoRoll, "Piano roll");
pub(crate) const BROWSER: WindowSpec = (PanelKind::Browser, FlIcon::Browser, "Browser");
pub(crate) const MIXER: WindowSpec = (PanelKind::Mixer, FlIcon::Mixer, "Mixer");
pub(crate) const PERFORMANCE: WindowSpec =
    (PanelKind::Performance, FlIcon::Performance, "Performance");
pub(crate) const PLUGIN_PICKER: ButtonSpec =
    ("plugin-picker", FlIcon::PluginPicker, "Plugin picker");
