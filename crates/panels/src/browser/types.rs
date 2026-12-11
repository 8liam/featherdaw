//! Browser types.

use std::path::PathBuf;

use gpui::component::input::InputState;
use gpui::{Entity, FocusHandle, SharedString, Subscription, UniformListScrollHandle};
use studio_library::{BrowseHistory, BrowserLists, EntryId, ExpandedSet, SearchQuery, VisibleRow};
use studio_plugin::ProcessorKind;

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
    pub(super) tab: BrowserTab,
    /// Every preset in the library, for the index revision it was found in.
    pub(super) presets: Option<(u64, Vec<EntryId>)>,
    /// Plugin names in the Plugins tab, with their kind.
    pub(super) plugins: Vec<(SharedString, ProcessorKind)>,
    /// Visited locations for Backspace and Shift+Backspace.
    pub(super) history: BrowseHistory,
    pub(super) _subscriptions: Vec<Subscription>,
}

pub(super) struct Preview {
    pub(super) path: PathBuf,
    pub(super) name: SharedString,
}

/// What the browser lists.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum BrowserTab {
    /// Starred and recent files above the folder tree.
    #[default]
    All,
    /// Files the open project uses.
    Project,
    /// Installed instruments and effects.
    Plugins,
    /// Every preset in the folders.
    Presets,
    /// Starred files.
    Starred,
}

/// A titled group of rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Section {
    Favorites,
    Recent,
    Instruments,
    Effects,
}

/// One row of the browser list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BrowserRow {
    /// The title of a section.
    Header(Section),
    /// A folder or file.
    Entry(VisibleRow),
    /// A plugin, by its index in `Browser::plugins`.
    Plugin(usize),
}

impl BrowserRow {
    pub(super) fn entry(self) -> Option<VisibleRow> {
        match self {
            Self::Header(_) | Self::Plugin(_) => None,
            Self::Entry(row) => Some(row),
        }
    }
}
