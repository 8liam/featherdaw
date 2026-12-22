//! Floating panel types.

use std::rc::Rc;

use gpui::{AnyView, App, ClickEvent, FocusHandle, Pixels, Point, SharedString, Window};
use studio_core::PanelGeometry;

/// Called when the title bar menu triangle is clicked.
pub type MenuHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// Whether a panel shows at its geometry, as a bare title bar, or over the whole workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PanelWindowState {
    /// At its saved geometry.
    #[default]
    Normal,
    /// Collapsed to its title bar.
    Minimized,
    /// Filling the workspace.
    Maximized,
}

/// A titled, movable, resizable container for a view.
pub struct FloatingPanel {
    pub(crate) title: SharedString,
    pub(crate) content: AnyView,
    pub(crate) geometry: PanelGeometry,
    pub(crate) header: Option<AnyView>,
    pub(crate) on_menu: Option<MenuHandler>,
    pub(crate) state: PanelWindowState,
    /// Around the title bar and the content.
    pub(super) focus_handle: FocusHandle,
    /// Where the panel's controls come in the tab order. It must not follow
    /// the stacking, which changes as panels take the focus.
    pub(super) tab_order: isize,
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
    /// Minimized, maximized or restored from the title bar.
    StateChanged(PanelWindowState),
}
