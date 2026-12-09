//! Global actions. The app handles them; toolbar and menus dispatch them.

use gpui::Action;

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
