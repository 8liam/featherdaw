//! Toolbar labels and layout constants.

use std::time::Duration;

use studio_core::{PanelKind, Snap};
use studio_ui::FlIcon;

pub(crate) const KEY_CONTEXT: &str = "Toolbar";

// Layout. Two rows like FL's default toolbar.
pub(crate) const ROW_HEIGHT: f32 = 30.0;
pub(crate) const ROW_GAP: f32 = 2.0;
pub(crate) const TOOLBAR_PADDING: f32 = 2.0;
/// Two rows, the gap between them and the padding above and below.
pub(crate) const TOOLBAR_HEIGHT: f32 = ROW_HEIGHT * 2.0 + ROW_GAP + TOOLBAR_PADDING * 2.0;
/// Space between panels of a row.
pub(crate) const PANEL_GAP: f32 = 8.0;
/// Space between buttons inside a panel.
pub(crate) const BUTTON_GAP: f32 = 2.0;
/// The menu words above and the hint panel below share this width.
pub(crate) const LEFT_PANEL_WIDTH: f32 = 292.0;
pub(crate) const RECESS_CORNER: f32 = 2.0;
pub(crate) const MENU_HEIGHT: f32 = 320.0;
/// Items that openstudio lacks are drawn faded.
pub(crate) const UNAVAILABLE_OPACITY: f32 = 0.35;
pub(crate) const UNAVAILABLE: &str = "Not available yet";

// Text menu words. Each opens the menu of the same name.
pub(crate) const MENU_FILE: &str = "FILE";
pub(crate) const MENU_EDIT: &str = "EDIT";
pub(crate) const MENU_ADD: &str = "ADD";
pub(crate) const MENU_PATTERNS: &str = "PATTERNS";
pub(crate) const MENU_VIEW: &str = "VIEW";
pub(crate) const MENU_OPTIONS: &str = "OPTIONS";
/// openstudio has no Tools menu yet, so the word is drawn faded.
pub(crate) const MENU_TOOLS: &str = "TOOLS";
pub(crate) const MENU_HELP: &str = "HELP";

// Text menu items. They mirror `component/menu.rs` until the shared menu lands.
pub(crate) const ITEM_OPEN: &str = "Open…";
pub(crate) const ITEM_SAVE: &str = "Save";
pub(crate) const ITEM_SAVE_AS: &str = "Save as…";
pub(crate) const ITEM_SAVE_NEW_VERSION: &str = "Save new version";
pub(crate) const ITEM_EXPORT_WAV: &str = "Export WAV…";
pub(crate) const ITEM_EXPORT_WAV24: &str = "Export WAV (24-bit)…";
pub(crate) const ITEM_UNDO: &str = "Undo / redo";
pub(crate) const ITEM_UNDO_STEP: &str = "Step back";
pub(crate) const ITEM_REDO: &str = "Redo";
pub(crate) const ITEM_ADD_CHANNEL: &str = "Channel";
pub(crate) const ITEM_ADD_PLAYLIST_TRACK: &str = "Playlist track";
pub(crate) const ITEM_NEXT_EMPTY_PATTERN: &str = "Empty pattern";
pub(crate) const ITEM_NEXT_PATTERN: &str = "Next pattern";
pub(crate) const ITEM_PREV_PATTERN: &str = "Previous pattern";
pub(crate) const ITEM_CLONE_PATTERN: &str = "Clone pattern";
pub(crate) const ITEM_RENAME_PATTERN: &str = "Rename pattern…";
pub(crate) const ITEM_TOGGLE_PLAYLIST: &str = "Playlist";
pub(crate) const ITEM_TOGGLE_CHANNEL_RACK: &str = "Channel rack";
pub(crate) const ITEM_TOGGLE_PIANO_ROLL: &str = "Piano roll";
pub(crate) const ITEM_TOGGLE_BROWSER: &str = "Browser";
pub(crate) const ITEM_TOGGLE_MIXER: &str = "Mixer";
pub(crate) const ITEM_CLOSE_ALL_PANELS: &str = "Close all panels";
pub(crate) const ITEM_TOGGLE_METRONOME: &str = "Metronome";
pub(crate) const ITEM_TOGGLE_TYPING_PIANO: &str = "Typing keyboard to piano";
pub(crate) const ITEM_TOGGLE_SNAP: &str = "Toggle snap";
pub(crate) const ITEM_AUDIO_MIDI_SETTINGS: &str = "Audio and MIDI settings";
pub(crate) const ITEM_RESTART_AUDIO: &str = "Restart audio";
pub(crate) const ITEM_OPEN_HELP: &str = "Keyboard shortcuts";

/// A toolbar button: element id, glyph and tooltip.
pub(crate) type ButtonSpec = (&'static str, FlIcon, &'static str);

// Recording panel.
pub(crate) const METRONOME: ButtonSpec = ("metronome", FlIcon::Metronome, "Metronome");
pub(crate) const WAIT_FOR_INPUT: ButtonSpec = (
    "wait-for-input",
    FlIcon::WaitForInput,
    "Wait for input to start playing",
);
pub(crate) const COUNT_IN: ButtonSpec = (
    "count-in",
    FlIcon::CountIn,
    "Count-in before recording (one bar)",
);
pub(crate) const STEP_EDIT: ButtonSpec = ("step-edit", FlIcon::StepEdit, "Step editing");
pub(crate) const BLEND: ButtonSpec = ("blend", FlIcon::BlendRecord, "Blend recording");
pub(crate) const TYPING_KEYBOARD: ButtonSpec = (
    "typing-keyboard",
    FlIcon::TypingKeyboard,
    "Typing keyboard to piano",
);

// Undo, save and render.
pub(crate) const UNDO: ButtonSpec = ("undo", FlIcon::Undo, "Undo / redo");
pub(crate) const SAVE: ButtonSpec = ("save", FlIcon::Save, "Save");
pub(crate) const RENDER: ButtonSpec = ("render", FlIcon::Render, "Export WAV");

// Transport.
pub(crate) const PAT_LABEL: &str = "PAT";
pub(crate) const SONG_LABEL: &str = "SONG";
pub(crate) const PLAY_MODE_HINT: &str = "Switch pattern / song mode";
pub(crate) const PLAY_MODE_WIDTH: f32 = 36.0;
pub(crate) const PLAY_MODE_TEXT: f32 = 9.0;
pub(crate) const PLAY: ButtonSpec = ("play", FlIcon::Play, "Play");
pub(crate) const PAUSE: ButtonSpec = ("play", FlIcon::Pause, "Pause");
pub(crate) const STOP: ButtonSpec = ("stop", FlIcon::Stop, "Stop");
pub(crate) const RECORD_ID: &str = "record";
pub(crate) const RECORD_HINT: &str = "Arm recording";
/// Face and glyph of the record button. Matches the tool button face.
pub(crate) const RECORD_SIZE: f32 = 26.0;
pub(crate) const RECORD_GLYPH: f32 = 15.0;
pub(crate) const RECORD_CORNER: f32 = 3.0;
pub(crate) const RECORD_BEVEL: f32 = 1.0;

// Time panel.
/// Bar, beat and tick. FL shows B:S:T when its middle digits count steps.
pub(crate) const BARS_LABEL: &str = "B:B:T";
pub(crate) const TIME_LABEL: &str = "M:S:CS";
pub(crate) const TIME_PANEL_HINT: &str = "Song position. Click to switch bars and time.";
/// Fits `001:01:000` and `0:00.00`.
pub(crate) const POSITION_CHARS: usize = 10;
pub(crate) const TIME_PANEL_WIDTH: f32 = 128.0;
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
pub(crate) const CPU_HINT: &str = "Audio render time as a share of the buffer time";
pub(crate) const CPU_BAR_HEIGHT: f32 = 3.0;
/// Samples kept for the scrolling CPU graph.
pub(crate) const CPU_HISTORY: usize = 24;
pub(crate) const CPU_GRAPH_HEIGHT: f32 = 8.0;
pub(crate) const PERCENT: f32 = 100.0;
pub(crate) const CPU_LABEL: &str = "CPU";

// Tempo and time signature.
pub(crate) const TEMPO_PRECISION: i64 = 1_000;
pub(crate) const TIME_SIGNATURE_SEPARATOR: &str = "/";
pub(crate) const NUMERATOR_HINT: &str = "Beats per bar. Drag or click to change.";
pub(crate) const DENOMINATOR_HINT: &str = "Beat unit. Drag or click to change.";
/// Common signatures offered on right-click, as `numerator/denominator`.
pub(crate) const TIME_SIGNATURE_PRESETS: [&str; 8] =
    ["2/4", "3/4", "4/4", "5/4", "6/8", "7/8", "9/8", "12/8"];

// Snap.
pub(crate) const SNAP_WIDTH: f32 = 84.0;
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
pub(crate) const PATTERN_WIDTH: f32 = 120.0;
pub(crate) const PATTERN_HINT: &str = "Select pattern";
pub(crate) const PATTERN_MENU_HINT: &str = "Pattern options";
pub(crate) const PATTERN_ADD_LABEL: &str = "+";
pub(crate) const PATTERN_ADD_HINT: &str = "Next empty pattern";
pub(crate) const PATTERN_NEXT: &str = "Next pattern";
pub(crate) const PATTERN_PREVIOUS: &str = "Previous pattern";
pub(crate) const PATTERN_CLONE: &str = "Clone pattern";
pub(crate) const PATTERN_RENAME: &str = "Rename pattern…";

// Window buttons in FL order.
pub(crate) type WindowSpec = (PanelKind, FlIcon, &'static str);
pub(crate) const PLAYLIST: WindowSpec = (PanelKind::Playlist, FlIcon::Playlist, "Playlist (F5)");
pub(crate) const CHANNEL_RACK: WindowSpec = (
    PanelKind::ChannelRack,
    FlIcon::ChannelRack,
    "Channel rack (F6)",
);
pub(crate) const PIANO_ROLL: WindowSpec =
    (PanelKind::PianoRoll, FlIcon::PianoRoll, "Piano roll (F7)");
#[cfg(target_os = "macos")]
pub(crate) const BROWSER: WindowSpec = (PanelKind::Browser, FlIcon::Browser, "Browser (Opt+F8)");
#[cfg(target_os = "linux")]
pub(crate) const BROWSER: WindowSpec = (PanelKind::Browser, FlIcon::Browser, "Browser (F8)");
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub(crate) const BROWSER: WindowSpec = (PanelKind::Browser, FlIcon::Browser, "Browser (Alt+F8)");
pub(crate) const MIXER: WindowSpec = (PanelKind::Mixer, FlIcon::Mixer, "Mixer (F9)");
pub(crate) const PLUGIN_PICKER: ButtonSpec =
    ("plugin-picker", FlIcon::PluginPicker, "Plugin picker");
