//! Floating panel types.

use std::rc::Rc;

use gpui::{
    AnyView, App, Bounds, ClickEvent, Entity, FocusHandle, Pixels, Point, SharedString, WeakEntity,
    Window,
};
use studio_core::PanelGeometry;

use crate::panel_snap::{Edges, Landing};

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
    /// The area it floats in, with the panels it can stick to.
    pub(super) space: Option<Entity<PanelSpace>>,
    /// Set while the panel fills the half or quarter it was let go on.
    pub(super) placed: Option<Placed>,
}

/// The area panels float in. The owner draws it over the panels, at the same
/// size as the area, and tells it which panels are on show.
#[derive(Default)]
pub struct PanelSpace {
    /// Where the area is in the window, once it has been drawn.
    pub(super) bounds: Option<Bounds<Pixels>>,
    pub(super) shown: Vec<WeakEntity<FloatingPanel>>,
}

/// A panel that fills a half or a quarter.
#[derive(Clone, Copy)]
pub(super) struct Placed {
    /// Its geometry there. Any other geometry means it has moved since.
    pub(super) geometry: PanelGeometry,
    /// The width and height it had before.
    pub(super) size: (f32, f32),
}

/// A press on the title bar or an edge, and what came of it.
#[derive(Clone, Copy)]
pub(super) struct Gesture {
    /// Where the button went down.
    pub(super) at: Point<Pixels>,
    /// Where the pointer is now.
    pub(super) pointer: Point<Pixels>,
    /// The panel's geometry before.
    pub(super) saved: PanelGeometry,
    /// Where it was drawn before.
    pub(super) shown: PanelGeometry,
    /// What the drag moves: `shown`, or the panel with its old size when it
    /// filled a half.
    pub(super) origin: PanelGeometry,
    /// The edges that move, or `None` to move the panel.
    pub(super) resize: Option<Edges>,
    /// Whether the pointer went far enough to count as a drag.
    pub(super) moving: bool,
    pub(super) landing: Landing,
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
