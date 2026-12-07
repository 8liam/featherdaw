//! Browser types.

use std::path::PathBuf;

use gpui::component::input::InputState;
use gpui::{Entity, FocusHandle, SharedString, Subscription, UniformListScrollHandle};
use studio_library::{EntryId, ExpandedSet, SearchQuery, VisibleRow};

/// The sample browser.
pub struct Browser {
    pub(super) focus_handle: FocusHandle,
    pub(super) search: Entity<InputState>,
    pub(super) query: SearchQuery,
    pub(super) rows: Vec<VisibleRow>,
    pub(super) expanded: ExpandedSet,
    pub(super) selected: Option<EntryId>,
    pub(super) last_preview: Option<Preview>,
    pub(super) revision: u64,
    pub(super) scroll: UniformListScrollHandle,
    pub(super) _subscriptions: Vec<Subscription>,
}

pub(super) struct Preview {
    pub(super) path: PathBuf,
    pub(super) name: SharedString,
}
