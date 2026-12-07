//! Step button types.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, Window};

/// Called with the new on state.
pub type ToggleHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

/// One pad of the step sequencer.
#[derive(IntoElement)]
#[allow(dead_code, reason = "STUB(B): read by the real component")]
pub struct StepButton {
    pub(crate) id: ElementId,
    pub(crate) on: bool,
    pub(crate) index: u32,
    pub(crate) accent: bool,
    pub(crate) on_toggle: Option<ToggleHandler>,
}

impl StepButton {
    /// A pad for step number `index`.
    pub fn new(id: impl Into<ElementId>, on: bool, index: u32) -> Self {
        Self {
            id: id.into(),
            on,
            index,
            accent: false,
            on_toggle: None,
        }
    }

    /// Uses the alternate beat group color.
    pub fn accent(mut self, accent: bool) -> Self {
        self.accent = accent;
        self
    }

    /// Called when clicked.
    pub fn on_toggle(mut self, handler: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_toggle = Some(Rc::new(handler));
        self
    }
}
