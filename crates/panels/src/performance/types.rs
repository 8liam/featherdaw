//! Launch grid state.

use gpui::{FocusHandle, Hsla, ScrollHandle, SharedString, Subscription};
use studio_core::audio::LaunchTarget;
use studio_core::{LaunchMode, PlaylistTrackId};

/// The launch grid. Columns are playlist tracks, rows are scenes.
pub struct Performance {
    pub(super) focus_handle: FocusHandle,
    /// What the mouse holds down, released on mouse up.
    pub(super) held: Option<LaunchTarget>,
    /// Sideways scroll of the track columns.
    pub(super) scroll: ScrollHandle,
    pub(super) _subscriptions: Vec<Subscription>,
}

/// One track column, ready to draw.
pub(super) struct Column {
    pub(super) track: PlaylistTrackId,
    pub(super) name: SharedString,
    pub(super) color: Hsla,
    /// One cell per scene.
    pub(super) cells: Vec<Cell>,
    /// The track plays a slot.
    pub(super) playing: bool,
    /// The track stops at the next boundary.
    pub(super) stopping: bool,
}

/// One cell of the grid, ready to draw.
#[derive(Clone)]
pub(super) struct Cell {
    /// `None` when the cell is empty.
    pub(super) slot: Option<CellSlot>,
    /// How far the loop is, 0.0 to 1.0, while the slot plays.
    pub(super) progress: Option<f32>,
    /// The slot starts at the next boundary.
    pub(super) queued: bool,
}

/// What a filled cell shows.
#[derive(Clone)]
pub(super) struct CellSlot {
    pub(super) name: SharedString,
    /// The clip's color; stop slots have none.
    pub(super) color: Option<Hsla>,
    pub(super) mode: LaunchMode,
    pub(super) key: Option<u8>,
}
