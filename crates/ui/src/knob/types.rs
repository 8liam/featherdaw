//! Knob types.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, SharedString, Window};

/// Called with a value in 0.0 to 1.0.
pub type ValueHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// Diameter of a knob.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KnobSize {
    /// Channel rack and mixer size.
    #[default]
    Small,
    /// Large size.
    Large,
}

/// A rotary control with a value in 0.0 to 1.0.
#[derive(IntoElement)]
pub struct Knob {
    pub(crate) id: ElementId,
    pub(crate) value: f32,
    pub(crate) default_value: f32,
    pub(crate) bipolar: bool,
    pub(crate) size: KnobSize,
    pub(crate) label: Option<SharedString>,
    pub(crate) on_change: Option<ValueHandler>,
    pub(crate) on_commit: Option<ValueHandler>,
}

impl Knob {
    /// A knob showing `value`.
    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            id: id.into(),
            value,
            default_value: 0.0,
            bipolar: false,
            size: KnobSize::default(),
            label: None,
            on_change: None,
            on_commit: None,
        }
    }

    /// Value restored by a reset.
    pub fn default_value(mut self, default_value: f32) -> Self {
        self.default_value = default_value;
        self
    }

    /// Draws from the center.
    pub fn bipolar(mut self, bipolar: bool) -> Self {
        self.bipolar = bipolar;
        self
    }

    /// Diameter.
    pub fn size(mut self, size: KnobSize) -> Self {
        self.size = size;
        self
    }

    /// Name used in hints.
    pub fn label(mut self, label: SharedString) -> Self {
        self.label = Some(label);
        self
    }

    /// Called while dragging.
    pub fn on_change(mut self, handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_change = Some(Rc::new(handler));
        self
    }

    /// Called once on release.
    pub fn on_commit(mut self, handler: impl Fn(f32, &mut Window, &mut App) + 'static) -> Self {
        self.on_commit = Some(Rc::new(handler));
        self
    }
}

mod gesture;
pub(crate) use gesture::{ValueControl, ValueGesture};
