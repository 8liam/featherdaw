//! Fader types.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, Pixels, SharedString, Window};

use crate::knob::{ContextAction, ValueHandler, ValueText};
use crate::theme::ThemeColors;

/// A vertical control with a value in 0.0 to 1.0.
#[derive(IntoElement)]
pub struct Fader {
    pub(crate) id: ElementId,
    pub(crate) value: f32,
    pub(crate) default_value: f32,
    pub(crate) step: f32,
    pub(crate) tab_stop: bool,
    pub(crate) page_wheel: bool,
    pub(crate) label: Option<SharedString>,
    pub(crate) value_text: Option<ValueText>,
    pub(crate) height: Option<Pixels>,
    pub(crate) selected: bool,
    pub(crate) on_change: Option<ValueHandler>,
    pub(crate) on_commit: Option<ValueHandler>,
    pub(crate) context: Vec<ContextAction>,
    pub(crate) colors: Option<ThemeColors>,
}

impl Fader {
    /// A fader showing `value`.
    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            id: id.into(),
            value,
            default_value: 0.0,
            step: 0.0,
            tab_stop: true,
            page_wheel: false,
            label: None,
            value_text: None,
            height: None,
            selected: false,
            on_change: None,
            on_commit: None,
            context: Vec::new(),
            colors: None,
        }
    }

    /// Colors to draw in; the default is the theme's. An editor with an
    /// accent of its own passes [`ThemeColors::with_accent`].
    pub fn colors(mut self, colors: ThemeColors) -> Self {
        self.colors = Some(colors);
        self
    }

    /// Adds an entry to the right-click menu.
    pub fn context_action(mut self, action: ContextAction) -> Self {
        self.context.push(action);
        self
    }

    /// Value restored by a reset.
    pub fn default_value(mut self, default_value: f32) -> Self {
        self.default_value = default_value;
        self
    }

    /// Whether Tab stops here. Defaults to true.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Distance between two settings of a value that only takes some. An
    /// arrow key moves at least this far.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
        self
    }

    /// Name a screen reader speaks.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Leaves the wheel to the page the control sits on. It then changes the
    /// value only while the control has the focus, or with Ctrl, Alt or
    /// Command held.
    pub fn on_scrolled_page(mut self) -> Self {
        self.page_wheel = true;
        self
    }

    /// The value as a screen reader speaks it, as in `-3.2 dB`.
    pub fn value_text(mut self, text: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.value_text = Some(Rc::new(text));
        self
    }

    /// Overrides the theme height.
    pub fn height(mut self, height: Pixels) -> Self {
        self.height = Some(height);
        self
    }

    /// Paints the green cap of the selected track.
    pub fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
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
