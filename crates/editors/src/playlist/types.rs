//! Playlist view types.

use crate::shared::{header::EditorHeader, types::Editor};
use gpui::Entity;

/// The song arrangement editor.
pub struct Playlist {
    pub(super) editor: Entity<Editor>,
    pub(super) header: Entity<EditorHeader>,
}

pub(crate) fn editor_context(typing_piano: bool) -> &'static str {
    if typing_piano {
        super::config::TYPING_CONTEXT
    } else {
        super::config::KEY_CONTEXT
    }
}

/// What a Draw or Paint click places, chosen in the clip picker.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum PlaceSource {
    /// The current pattern.
    #[default]
    Pattern,
    /// This audio clip channel's sample.
    Audio(studio_core::ChannelId),
    /// This automation envelope.
    Automation(studio_core::AutomationId),
}

/// Playlist-only commands, dispatched through `Command::Playlist`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlaylistCommand {
    /// Copy the sources of the selected clips (FL's Make unique).
    MakeUnique,
    /// Add a time marker at the play position.
    AddMarker,
    /// Show or hide the clip picker.
    TogglePicker,
}

/// A popup menu opened on the playlist canvas, where no element can own a
/// context menu.
pub(crate) struct OpenMenu {
    /// Window position of the menu's top-left corner.
    pub(crate) at: gpui::Point<gpui::Pixels>,
    /// The menu.
    pub(crate) view: Entity<gpui::component::menu::PopupMenu>,
    pub(crate) _dismiss: gpui::Subscription,
}

/// Playlist state the piano roll does not use.
pub(crate) struct Arrangement {
    /// What Draw and Paint place.
    pub(crate) place: PlaceSource,
    /// Whether the clip picker is shown.
    pub(crate) picker_open: bool,
    /// The clip, track or marker menu, while open.
    pub(crate) menu: Option<OpenMenu>,
}

impl Default for Arrangement {
    fn default() -> Self {
        Self {
            place: PlaceSource::default(),
            picker_open: true,
            menu: None,
        }
    }
}
