//! Global actions. The app handles them; toolbar and menus dispatch them.

use std::path::PathBuf;

use gpui::{Action, App};

gpui::actions!(
    studio,
    [
        TogglePlay,
        PlayPause,
        StopPlayback,
        ToggleRecord,
        ToggleCountIn,
        AudioMidiSettings,
        ToggleSongMode,
        ToggleMetronome,
        Panic,
        ToggleTypingPiano,
        Undo,
        UndoStep,
        Redo,
        Open,
        Save,
        SaveAs,
        SaveNewVersion,
        ExportWav,
        ExportWav24,
        AddChannel,
        AddPlaylistTrack,
        RestartAudio,
        ToggleSnap,
        NextPattern,
        PrevPattern,
        NextEmptyPattern,
        ClonePattern,
        RenamePattern,
        TogglePlaylist,
        ToggleChannelRack,
        TogglePianoRoll,
        ToggleMixer,
        ToggleBrowser,
        MaximizePlaylist,
        CloseFocusedPanel,
        CloseAllPanels,
        CyclePanels,
        OpenHelp,
        OpenDemo,
    ]
);

/// Opens an entry of the recent files list.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct OpenRecent {
    /// Position in the list, starting at zero.
    pub index: usize,
}

/// Opens a project file, asking about unsaved changes first as File > Open
/// does.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = studio, no_json)]
pub struct OpenPath {
    /// The `.osp` file.
    pub path: PathBuf,
}

/// Asks the app to open `path` through [`OpenPath`]. Safe to call from a
/// window's own event handler: the action goes out once the window is free.
pub fn request_open(path: PathBuf, cx: &mut App) {
    cx.defer(move |cx| cx.dispatch_action(&OpenPath { path }));
}
