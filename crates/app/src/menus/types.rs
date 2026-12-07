//! Menu types and app-only actions.

use gpui::Action;

/// A menu item whose key has no Cmd. macOS would otherwise take the key as a
/// menu shortcut while a text input has focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MenuCommand {
    PlayStop,
    SongMode,
    NextPattern,
    PrevPattern,
    RenamePattern,
    Snap,
    Playlist,
    ChannelRack,
    PianoRoll,
    Mixer,
    Browser,
    Maximize,
    CloseAll,
    Help,
    Recent(usize),
}

/// Carries a `MenuCommand`.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = openstudio, no_json)]
pub(crate) struct FromMenu(pub(crate) MenuCommand);

gpui::actions!(
    openstudio,
    [
        Hide,
        Minimize,
        ExportWav24,
        AddChannel,
        AddPlaylistTrack,
        ToggleDebugOverlay,
        RestartAudio
    ]
);
