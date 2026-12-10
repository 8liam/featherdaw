//! Browser types.

use std::path::PathBuf;

use gpui::component::input::InputState;
use gpui::{Entity, FocusHandle, SharedString, Subscription, UniformListScrollHandle};
use studio_library::{BrowserLists, EntryId, ExpandedSet, SearchQuery, VisibleRow};

/// The sample browser.
pub struct Browser {
    pub(super) focus_handle: FocusHandle,
    pub(super) search: Entity<InputState>,
    pub(super) query: SearchQuery,
    pub(super) rows: Vec<BrowserRow>,
    pub(super) lists: BrowserLists,
    pub(super) cursor: Option<usize>,
    pub(super) expanded: ExpandedSet,
    pub(super) selected: Option<EntryId>,
    pub(super) last_preview: Option<Preview>,
    pub(super) hovered: Option<EntryId>,
    pub(super) peaks: super::peaks::HoverPeaks,
    pub(super) revision: u64,
    pub(super) scroll: UniformListScrollHandle,
    pub(super) _subscriptions: Vec<Subscription>,
}

pub(super) struct Preview {
    pub(super) path: PathBuf,
    pub(super) name: SharedString,
}

/// A list above the folder tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    Favorites,
    Recent,
}

/// One row of the browser list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BrowserRow {
    /// The title of a section.
    Header(Section),
    /// A folder or file.
    Entry(VisibleRow),
}

impl BrowserRow {
    pub(super) fn entry(self) -> Option<VisibleRow> {
        match self {
            Self::Header(_) => None,
            Self::Entry(row) => Some(row),
        }
    }
}
