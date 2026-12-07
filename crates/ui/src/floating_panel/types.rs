//! Floating panel types.

use gpui::{AnyView, Pixels, Point, SharedString};
use studio_core::PanelGeometry;

/// A titled, movable, resizable container for a view.
pub struct FloatingPanel {
    pub(crate) title: SharedString,
    pub(crate) content: AnyView,
    pub(crate) geometry: PanelGeometry,
    pub(super) gesture: Option<Gesture>,
}

#[derive(Clone, Copy)]
pub(super) struct Gesture {
    pub(super) at: Point<Pixels>,
    pub(super) geometry: PanelGeometry,
    pub(super) resize: bool,
}

/// Emitted by `FloatingPanel`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum FloatingPanelEvent {
    /// Dragged to a new position.
    Moved(PanelGeometry),
    /// Resized.
    Resized(PanelGeometry),
    /// The close button was pressed.
    CloseRequested,
    /// Clicked; the workspace raises it.
    Focused,
}
