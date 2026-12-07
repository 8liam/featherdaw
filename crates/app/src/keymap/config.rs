//! Keystrokes and context predicates.

/// Bindings with Cmd work everywhere in the workspace.
pub(crate) const WORKSPACE: &str = "Workspace";
/// Workspace bindings without Cmd must not fire while typing in an input.
pub(crate) const WORKSPACE_NOT_INPUT: &str = "Workspace && !Input";
/// Quits the app.
pub(crate) const QUIT: &str = "cmd-q";

/// Start or stop playback.
pub(crate) const TOGGLE_PLAY: &str = "space";
/// Start or pause playback.
pub(crate) const PLAY_PAUSE: &str = "cmd-space";
/// Pattern or song mode.
pub(crate) const SONG_MODE: &str = "l";
/// Metronome.
pub(crate) const METRONOME: &str = "cmd-m";
/// Stop all sound.
pub(crate) const PANIC: &str = "cmd-h";
/// Typing keyboard to piano.
pub(crate) const TYPING_PIANO: &str = "cmd-t";
/// FL's undo and redo toggle.
pub(crate) const UNDO: &str = "cmd-z";
/// Undo step by step.
pub(crate) const UNDO_STEP: &str = "cmd-alt-z";
/// Redo.
pub(crate) const REDO: &str = "cmd-shift-z";
/// Open a project.
pub(crate) const OPEN: &str = "cmd-o";
/// Save.
pub(crate) const SAVE: &str = "cmd-s";
/// Save as.
pub(crate) const SAVE_AS: &str = "cmd-shift-s";
/// Save a numbered copy.
pub(crate) const SAVE_NEW_VERSION: &str = "cmd-n";
/// Export the song.
pub(crate) const EXPORT: &str = "cmd-r";
/// Recent files, first to ninth.
pub(crate) const OPEN_RECENT: [&str; 9] = [
    "alt-1", "alt-2", "alt-3", "alt-4", "alt-5", "alt-6", "alt-7", "alt-8", "alt-9",
];
/// Snap on or off.
pub(crate) const TOGGLE_SNAP: &str = "backspace";
/// Next pattern.
pub(crate) const NEXT_PATTERN: &str = "=";
/// Previous pattern.
pub(crate) const PREV_PATTERN: &str = "-";
/// Next empty pattern.
pub(crate) const NEXT_EMPTY_PATTERN: &str = "cmd-f4";
/// Clone pattern.
pub(crate) const CLONE_PATTERN: &str = "cmd-shift-c";
/// Rename pattern.
pub(crate) const RENAME_PATTERN: &str = "f2";
/// Playlist.
pub(crate) const PLAYLIST: &str = "f5";
/// Channel rack.
pub(crate) const CHANNEL_RACK: &str = "f6";
/// Piano roll.
pub(crate) const PIANO_ROLL: &str = "f7";
/// Mixer.
pub(crate) const MIXER: &str = "f9";
/// Browser.
pub(crate) const BROWSER: &str = "alt-f8";
/// Maximize or restore the playlist.
pub(crate) const MAXIMIZE: &str = "enter";
/// Close the focused panel.
pub(crate) const CLOSE_PANEL: &str = "escape";
/// Close every floating panel.
pub(crate) const CLOSE_ALL: &str = "f12";
/// Focus the next panel.
pub(crate) const CYCLE: &str = "tab";
/// Shortcut list.
pub(crate) const HELP: &str = "f1";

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
