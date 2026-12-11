//! Workspace constants and strings.

use studio_core::PanelKind;

/// Key context of the root view.
pub(super) const KEY_CONTEXT: &str = "Workspace";
/// Context set by text inputs.
pub(super) const INPUT_CONTEXT: &str = "Input";
/// Element id of the browser split.
pub(super) const SPLIT_ID: &str = "workspace-split";
/// Narrowest browser, in pixels.
pub(super) const BROWSER_MIN_WIDTH: f32 = 180.0;
/// Widest browser, in pixels.
pub(super) const BROWSER_MAX_WIDTH: f32 = 520.0;

/// The floating panels, back to front in a new window.
pub(super) const FLOATING: [PanelKind; 3] = [
    PanelKind::Mixer,
    PanelKind::PianoRoll,
    PanelKind::ChannelRack,
];
/// Order Tab walks through.
pub(super) const CYCLE: [PanelKind; 4] = [
    PanelKind::Playlist,
    PanelKind::ChannelRack,
    PanelKind::PianoRoll,
    PanelKind::Mixer,
];

pub(super) const CHANNEL_RACK_TITLE: &str = "Channel rack";

/// Project file extension.
pub(super) const PROJECT_EXTENSION: &str = "osp";
/// Export file extension.
pub(super) const WAV_EXTENSION: &str = "wav";
/// MIDI file extension.
pub(super) const MIDI_EXTENSION: &str = "mid";
pub(super) const MIDI_IMPORT_PROMPT: &str = "Import";
pub(super) const MIDI_EXPORTED: &str = "Exported";
pub(super) const MIDI_IMPORTED: &str = "Imported";
pub(super) const MIDI_NOTES_SUFFIX: &str = "notes";
pub(super) const MIDI_EXPORT_FAILED: &str = "MIDI export failed";
pub(super) const MIDI_IMPORT_FAILED: &str = "MIDI import failed";
pub(super) const MIDI_NO_CHANNEL: &str = "Select a channel to import into first.";
pub(super) const SCORE_LOG_DUMPED: &str = "Dumped";
pub(super) const SCORE_LOG_EMPTY: &str =
    "The score log has no notes yet. Play on a MIDI keyboard first.";
/// Marks unsaved changes in the window title.
pub(super) const DIRTY_MARK: &str = " *";
/// Between the project name and the app name in the title.
pub(super) const TITLE_SEPARATOR: &str = " - ";
/// Added to the name of a cloned pattern.
pub(super) const CLONE_SUFFIX: &str = " copy";

pub(super) const OPEN_PROMPT: &str = "Open";
pub(super) const OPEN_FAILED: &str = "Could not open the project";
pub(super) const SAVE_FAILED: &str = "Could not save the project";
pub(super) const DIALOG_FAILED: &str = "The file dialog failed";
pub(super) const NO_DEMO: &str = "The demo song is not installed.";
pub(super) const NO_RECENT: &str = "There is no such recent project.";
pub(super) const CLEAR_RECENT_FAILED: &str = "Could not clear the recent projects";
pub(super) const NO_AUDIO: &str = "Running without audio";
pub(super) const AUDIO_FAILED: &str = "Could not restart audio";
pub(super) const RESTART_AUDIO: &str = "Restart audio";
pub(super) const EXPORTING: &str = "Exporting WAV...";
pub(super) const EXPORT_CANCEL: &str = "Cancel";
pub(super) const EXPORT_CANCELLING: &str = "Cancelling";
pub(super) const EXPORT_CANCELLED: &str = "Export cancelled";
/// Progress is shared as whole thousandths so an atomic integer can carry it.
pub(super) const PERMILLE_SCALE: f32 = 1000.0;
pub(super) const EXPORT_REFRESH_MS: u64 = 100;
pub(super) const EXPORTED: &str = "Exported";
pub(super) const EXPORT_FAILED: &str = "Export failed";
pub(super) const EXPORT_BUSY: &str = "An export is already running.";
pub(super) const EXPORT_EMPTY: &str = "The playlist is empty, so there is nothing to export.";
pub(super) const EXPORT_MISSING: &str = "Some samples are not loaded and will be silent";

pub(super) const RENAME_PATTERN_TITLE: &str = "Rename pattern";
pub(super) const CLONE_PATTERN_LABEL: &str = "Clone pattern";
pub(super) const LAST_PATTERN_KEPT: &str = "The last pattern cannot be deleted.";
pub(super) const TYPING_ON: &str = "Typing keyboard to piano on. Tools need Shift.";
pub(super) const TYPING_OFF: &str = "Typing keyboard to piano off.";
pub(super) const ADDED_CHANNEL_PREFIX: &str = "Sampler";
pub(super) const FIRST_HINT: &str =
    "F1 lists the shortcuts. On Mac laptops, hold fn for the F-keys.";

pub(super) const RECOVERY_TITLE: &str = "Recover an autosave?";
pub(super) const RECOVERY_BODY: &str =
    "openstudio did not close cleanly. Open the latest backup as an unsaved copy?";
pub(super) const RECOVERY_OPEN: &str = "Open backup";
pub(super) const RECOVERY_SKIP: &str = "Skip";
