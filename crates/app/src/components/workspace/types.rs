//! Workspace types.

use gpui::{Entity, FocusHandle};
use studio_editors::Playlist;
use studio_panels::{Browser, HintBar, Toolbar};

/// Owns the layout of the main window.
pub(crate) struct Workspace {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) toolbar: Entity<Toolbar>,
    pub(crate) browser: Entity<Browser>,
    pub(crate) playlist: Entity<Playlist>,
    pub(crate) hint_bar: Entity<HintBar>,
}
