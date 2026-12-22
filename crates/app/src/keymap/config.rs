//! Keystrokes and context predicates.

/// Bindings with the primary modifier work everywhere in the workspace.
pub(crate) const WORKSPACE: &str = "Workspace";
/// Workspace bindings without the primary modifier must not fire while typing in an input.
pub(crate) const WORKSPACE_NOT_INPUT: &str = "Workspace && !Input";
/// Quits the app.
pub(crate) const QUIT: &str = studio_ui::primary_shortcut!("q");

/// Start or stop playback.
pub(crate) const TOGGLE_PLAY: &str = "space";
/// Start or pause playback.
pub(crate) const PLAY_PAUSE: &str = studio_ui::primary_shortcut!("space");
/// Settings window on the MIDI tab.
pub(crate) const MIDI_SETTINGS: &str = "f10";
/// Settings window on the project info tab.
pub(crate) const PROJECT_INFO: &str = "f11";
/// Pattern or song mode.
pub(crate) const SONG_MODE: &str = "l";
/// Metronome.
pub(crate) const METRONOME: &str = studio_ui::primary_shortcut!("m");
/// Stop all sound.
#[cfg(target_os = "macos")]
pub(crate) const PANIC: &str = studio_ui::primary_shortcut!("h");
/// Ctrl+H is the text input's Replace shortcut.
#[cfg(not(target_os = "macos"))]
pub(crate) const PANIC: &str = studio_ui::primary_shortcut!("shift-h");

/// Typing keyboard to piano.
pub(crate) const TYPING_PIANO: &str = studio_ui::primary_shortcut!("t");
/// FL's undo and redo toggle.
pub(crate) const UNDO: &str = studio_ui::primary_shortcut!("z");
/// Undo step by step.
pub(crate) const UNDO_STEP: &str = studio_ui::primary_shortcut!("alt-z");
/// Redo.
pub(crate) const REDO: &str = studio_ui::primary_shortcut!("shift-z");
/// Open a project.
pub(crate) const OPEN: &str = studio_ui::primary_shortcut!("o");
/// Save.
pub(crate) const SAVE: &str = studio_ui::primary_shortcut!("s");
/// Save as.
pub(crate) const SAVE_AS: &str = studio_ui::primary_shortcut!("shift-s");
/// Save a numbered copy.
pub(crate) const SAVE_NEW_VERSION: &str = studio_ui::primary_shortcut!("n");
/// Export the song.
pub(crate) const EXPORT: &str = studio_ui::primary_shortcut!("r");
/// Export the song as a MIDI file (FL: Ctrl+Shift+M).
pub(crate) const EXPORT_MIDI: &str = studio_ui::primary_shortcut!("shift-m");
/// Recent files, first to ninth.
pub(crate) const OPEN_RECENT: [&str; 9] = [
    "alt-1", "alt-2", "alt-3", "alt-4", "alt-5", "alt-6", "alt-7", "alt-8", "alt-9",
];
/// Snap on or off.
pub(crate) const TOGGLE_SNAP: &str = "backspace";
/// Next pattern.
pub(crate) const NEXT_PATTERN: &str = "=";
/// Next pattern on the numpad, FL's key; numpad minus is `PREV_PATTERN`.
pub(crate) const NEXT_PATTERN_NUMPAD: &str = "+";
/// Previous pattern.
pub(crate) const PREV_PATTERN: &str = "-";
/// Next empty pattern.
pub(crate) const NEXT_EMPTY_PATTERN: &str = studio_ui::primary_shortcut!("f4");
/// Clone pattern.
pub(crate) const CLONE_PATTERN: &str = studio_ui::primary_shortcut!("shift-c");
/// Rename pattern.
pub(crate) const RENAME_PATTERN: &str = "f2";
/// Next empty pattern, then name it.
pub(crate) const NEXT_EMPTY_PATTERN_NAMED: &str = "f4";
/// First empty pattern from the top of the list.
pub(crate) const FIRST_EMPTY_PATTERN: &str = "shift-f4";
/// Insert an empty pattern before the current one.
pub(crate) const INSERT_PATTERN: &str = studio_ui::primary_shortcut!("shift-insert");
/// Delete the current pattern. macOS keyboards name Backspace "Delete" and
/// most have no forward delete key, so both keys are bound there.
pub(crate) const DELETE_PATTERN: &[&str] = if cfg!(target_os = "macos") {
    &["cmd-shift-delete", "cmd-shift-backspace"]
} else {
    &["ctrl-shift-delete"]
};
/// Move the current pattern up the list.
pub(crate) const MOVE_PATTERN_UP: &str = studio_ui::primary_shortcut!("shift-up");
/// Move the current pattern down the list.
pub(crate) const MOVE_PATTERN_DOWN: &str = studio_ui::primary_shortcut!("shift-down");
/// Plugin picker. Linux keeps F8 for the browser, since Alt+F8 is a window
/// manager key there.
#[cfg(not(target_os = "linux"))]
pub(crate) const PLUGIN_PICKER: &str = "f8";
/// Playlist.
pub(crate) const PLAYLIST: &str = "f5";
/// Channel rack.
pub(crate) const CHANNEL_RACK: &str = "f6";
/// Piano roll.
pub(crate) const PIANO_ROLL: &str = "f7";
/// Mixer.
pub(crate) const MIXER: &str = "f9";
/// Browser.
pub(crate) use studio_ui::bindings::BROWSER_KEY as BROWSER;
/// Launch grid.
pub(crate) const PERFORMANCE: &str = "shift-f5";
/// Maximize or restore the playlist.
pub(crate) const MAXIMIZE: &str = "enter";
/// Close the focused panel.
pub(crate) const CLOSE_PANEL: &str = "escape";
/// Close every floating panel.
pub(crate) const CLOSE_ALL: &str = "f12";
/// Focus the next panel.
pub(crate) const CYCLE: &str = "tab";
/// Focus the next or the previous control. Plain Tab does so once a control
/// has the focus.
pub(crate) const NEXT_CONTROL: &str = "ctrl-tab";
pub(crate) const PREVIOUS_CONTROL: &str = "ctrl-shift-tab";
/// Command palette. FL has none; Ctrl+K is FL's channel rack graph editor,
/// so the palette takes a key FL leaves free.
pub(crate) const COMMAND_PALETTE: &str = studio_ui::primary_shortcut!("shift-p");
/// Shortcut list.
pub(crate) const HELP: &str = "f1";
/// Shortcut list, as `?` on keyboards that report Shift and as the symbol on
/// those that do not.
pub(crate) const HELP_KEYS: [&str; 2] = ["shift-/", "?"];

/// Typing keyboard to piano: key and semitones above the base key. Two rows,
/// white keys on Z to M and Q to U, black keys on the row above each. FL's own
/// layout was not checked against a source.
pub(crate) const PIANO_KEYS: [(&str, u8); 24] = [
    ("z", 0),
    ("s", 1),
    ("x", 2),
    ("d", 3),
    ("c", 4),
    ("v", 5),
    ("g", 6),
    ("b", 7),
    ("h", 8),
    ("n", 9),
    ("j", 10),
    ("m", 11),
    ("q", 12),
    ("2", 13),
    ("w", 14),
    ("3", 15),
    ("e", 16),
    ("r", 17),
    ("5", 18),
    ("t", 19),
    ("6", 20),
    ("y", 21),
    ("7", 22),
    ("u", 23),
];
/// MIDI key of the lowest typing key.
pub(crate) const PIANO_BASE_KEY: u8 = 60;
/// Velocity of typed notes.
pub(crate) const PIANO_VELOCITY: f32 = 0.8;
