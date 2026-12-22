//! Knob types.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, SharedString, Window};

use crate::theme::ThemeColors;

/// Called with a value in 0.0 to 1.0.
pub type ValueHandler = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// Turns a value in 0.0 to 1.0 into readable text, such as `-3.2 dB`.
pub type ValueText = Rc<dyn Fn(f32) -> SharedString>;

/// Called when a context menu entry is chosen.
pub type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

/// An entry of a control's right-click menu, such as "Create automation clip".
#[derive(Clone)]
pub struct ContextAction {
    pub(crate) label: SharedString,
    pub(crate) handler: ActionHandler,
}

impl ContextAction {
    /// A menu entry that runs `handler` when chosen.
    pub fn new(
        label: impl Into<SharedString>,
        handler: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            label: label.into(),
            handler: Rc::new(handler),
        }
    }
}

/// Diameter of a knob.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum KnobSize {
    /// Channel rack and mixer size.
    #[default]
    Small,
    /// Large size.
    Large,
    /// Fits a 20 px panel title bar or a dense list row.
    Compact,
}

/// A rotary control with a value in 0.0 to 1.0.
#[derive(IntoElement)]
pub struct Knob {
    pub(crate) id: ElementId,
    pub(crate) value: f32,
    pub(crate) default_value: f32,
    pub(crate) step: f32,
    pub(crate) tab_stop: bool,
    pub(crate) page_wheel: bool,
    pub(crate) bipolar: bool,
    pub(crate) size: KnobSize,
    pub(crate) label: Option<SharedString>,
    pub(crate) value_text: Option<ValueText>,
    pub(crate) on_change: Option<ValueHandler>,
    pub(crate) on_commit: Option<ValueHandler>,
    pub(crate) context: Vec<ContextAction>,
    pub(crate) colors: Option<ThemeColors>,
}

impl Knob {
    /// A knob showing `value`.
    pub fn new(id: impl Into<ElementId>, value: f32) -> Self {
        Self {
            id: id.into(),
            value,
            default_value: 0.0,
            step: 0.0,
            tab_stop: true,
            page_wheel: false,
            bipolar: false,
            size: KnobSize::default(),
            label: None,
            value_text: None,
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

    /// Leaves the wheel to the page the control sits on. It then changes the
    /// value only while the control has the focus, or with Ctrl, Alt or
    /// Command held.
    pub fn on_scrolled_page(mut self) -> Self {
        self.page_wheel = true;
        self
    }

    /// Distance between two settings of a value that only takes some. An
    /// arrow key moves at least this far.
    pub fn step(mut self, step: f32) -> Self {
        self.step = step;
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

    /// Adds the value to the hover tooltip, as in `Volume: -3.2 dB`.
    pub fn value_text(mut self, text: impl Fn(f32) -> SharedString + 'static) -> Self {
        self.value_text = Some(Rc::new(text));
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

mod context;
mod gesture;
pub(crate) use context::with_context_menu;
pub(crate) use gesture::{ValueControl, ValueGesture};
