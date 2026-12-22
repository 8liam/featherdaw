//! Menu types and app-only actions.

use gpui::Action;
pub(crate) use studio_state::actions::{
    AddChannel, AddPlaylistTrack, ClearRecent, ExportWav24, Minimize, OpenCommandPalette,
    RestartAudio, ShowPluginPicker, ShowPlugins, ToggleDebugOverlay,
};
pub(crate) use studio_state::menu::MenuCommand;

/// A menu item whose key has no Cmd. macOS would otherwise take the key as a
/// menu shortcut while a text input has focus.
#[derive(Debug, Clone, PartialEq, Eq, Action)]
#[action(namespace = featherdaw, no_json)]
pub(crate) struct FromMenu(pub(crate) MenuCommand);

gpui::actions!(featherdaw, [Hide]);
