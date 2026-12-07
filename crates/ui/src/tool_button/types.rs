//! Tool button types.

use std::rc::Rc;

use gpui::component::IconName;
use gpui::{App, ClickEvent, ElementId, IntoElement, SharedString, Window};

/// Called on click.
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// An icon button with an active state.
#[derive(IntoElement)]
#[allow(dead_code, reason = "STUB(B): read by the real component")]
pub struct ToolButton {
    pub(crate) id: ElementId,
    pub(crate) icon: IconName,
    pub(crate) active: bool,
    pub(crate) tooltip: Option<SharedString>,
    pub(crate) on_click: Option<ClickHandler>,
}

impl ToolButton {
    /// A button showing `icon`.
    pub fn new(id: impl Into<ElementId>, icon: IconName, active: bool) -> Self {
        Self {
            id: id.into(),
            icon,
            active,
            tooltip: None,
            on_click: None,
        }
    }

    /// Text shown on hover.
    pub fn tooltip(mut self, tooltip: SharedString) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    /// Called on click.
    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}
