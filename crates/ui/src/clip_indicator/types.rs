//! Clip indicator types.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, Pixels, SharedString, Window};

/// Called when the light is clicked.
pub type ResetHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// A light that stays lit after a signal clips until it is clicked.
#[derive(IntoElement)]
pub struct ClipIndicator {
    pub(crate) id: ElementId,
    pub(crate) clipped: bool,
    pub(crate) width: Option<Pixels>,
    pub(crate) tooltip: Option<SharedString>,
    pub(crate) on_reset: Option<ResetHandler>,
}

impl ClipIndicator {
    /// A light, lit when `clipped`.
    pub fn new(id: impl Into<ElementId>, clipped: bool) -> Self {
        Self {
            id: id.into(),
            clipped,
            width: None,
            tooltip: None,
            on_reset: None,
        }
    }

    /// Width. Defaults to the meter width.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Text shown on hover.
    pub fn tooltip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Called on click, usually to clear the latch and the peak hold.
    pub fn on_reset(mut self, handler: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.on_reset = Some(Rc::new(handler));
        self
    }
}
