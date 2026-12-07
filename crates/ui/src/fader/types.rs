//! Fader types.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, Pixels, Window};

use crate::knob::ValueHandler;

/// A vertical control with a value in 0.0 to 1.0.
#[derive(IntoElement)]
#[allow(dead_code, reason = "STUB(B): read by the real component")]
pub struct Fader {
    pub(crate) id: ElementId,
    pub(crate) value: f32,
    pub(crate) default_value: f32,
    pub(crate) height: Option<Pixels>,
    pub(crate) on_change: Option<ValueHandler>,
    pub(crate) on_commit: Option<ValueHandler>,
}

impl Fader {
    /// A fader showing `value`.
    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            id: id.into(),
            value,
            default_value: 0.0,
            height: None,
            on_change: None,
            on_commit: None,
        }
    }

    /// Value restored by a reset.
    pub fn default_value(mut self, default_value: f32) -> Self {
        self.default_value = default_value;
        self
    }

    /// Overrides the theme height.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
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
