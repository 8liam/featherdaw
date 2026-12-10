//! Menu strings.

pub(super) const APP_MENU: &str = "openstudio";
pub(super) const HIDE: &str = "Hide openstudio";
pub(super) const QUIT: &str = "Quit openstudio";

pub(super) const FILE: &str = "File";
pub(super) const OPEN: &str = "Open...";
pub(super) const OPEN_RECENT: &str = "Open recent";
pub(super) const CLEAR_RECENT: &str = "Clear list";
pub(super) const SAVE: &str = "Save";
pub(super) const SAVE_AS: &str = "Save as...";
pub(super) const SAVE_NEW_VERSION: &str = "Save new version";
pub(super) const EXPORT_16: &str = "Export WAV (16-bit)...";
pub(super) const EXPORT_24: &str = "Export WAV (24-bit)...";

pub(super) const EDIT: &str = "Edit";
pub(super) const UNDO: &str = "Undo / redo last edit";
pub(super) const UNDO_STEP: &str = "Undo";
pub(super) const REDO: &str = "Redo";

pub(super) const ADD: &str = "Add";
pub(super) const ADD_CHANNEL: &str = "Sampler channel";
pub(super) const ADD_TRACK: &str = "Playlist track";
pub(super) const ADD_PATTERN: &str = "Empty pattern  (Cmd+F4)";

pub(super) const PATTERNS: &str = "Patterns";
pub(super) const NEXT_PATTERN: &str = "Next pattern  (=)";
pub(super) const PREV_PATTERN: &str = "Previous pattern  (-)";
pub(super) const CLONE_PATTERN: &str = "Clone pattern";
pub(super) const RENAME_PATTERN: &str = "Rename pattern...  (F2)";

pub(super) const VIEW: &str = "View";
pub(super) const PLAYLIST: &str = "Playlist  (F5)";
pub(super) const CHANNEL_RACK: &str = "Channel rack  (F6)";
pub(super) const PIANO_ROLL: &str = "Piano roll  (F7)";
pub(super) const MIXER: &str = "Mixer  (F9)";
pub(super) const BROWSER: &str = "Browser";
pub(super) const MAXIMIZE: &str = "Maximize playlist  (Return)";
pub(super) const CLOSE_ALL: &str = "Close all panels  (F12)";
pub(super) const DEBUG_OVERLAY: &str = "Debug overlay";

pub(super) const OPTIONS: &str = "Options";
pub(super) const PLAY_STOP: &str = "Play / stop  (Space)";
pub(super) const SONG_MODE: &str = "Pattern / song mode  (L)";
pub(super) const METRONOME: &str = "Metronome";
pub(super) const TYPING_PIANO: &str = "Typing keyboard to piano";
#[cfg(target_os = "macos")]
pub(super) const TOGGLE_SNAP: &str = "Snap on / off  (Delete)";
#[cfg(not(target_os = "macos"))]
pub(super) const TOGGLE_SNAP: &str = "Snap on / off  (Backspace)";
pub(super) const PANIC: &str = "Stop all sound";
pub(super) const RESTART_AUDIO: &str = "Restart audio";
pub(super) const PLUGINS: &str = "Plugins...";

pub(super) const WINDOW: &str = "Window";
pub(super) const MINIMIZE: &str = "Minimize";

pub(super) const HELP: &str = "Help";
pub(super) const COMMAND_PALETTE: &str = "Command palette";
pub(super) const SHORTCUTS: &str = "Keyboard shortcuts  (F1)";
pub(super) const OPEN_DEMO: &str = "Open demo song";
