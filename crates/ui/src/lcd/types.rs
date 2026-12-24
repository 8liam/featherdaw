//! LCD types.

use std::rc::Rc;

use gpui::{App, ElementId, IntoElement, Pixels, SharedString, Size, Window};

/// Called with signed steps.
pub type StepHandler = Rc<dyn Fn(i32, &mut Window, &mut App)>;

/// Face of an LCD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LcdStyle {
    /// Slate face with pale digits, like the time panel.
    #[default]
    Slate,
    /// Pale field with dark text, like the pattern selector.
    Pale,
}

/// Height of an LCD.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LcdSize {
    /// Toolbar and panel body size.
    #[default]
    Regular,
    /// Fits a panel title bar.
    Compact,
}

/// An FL-style display that can be dragged or clicked to change its value.
#[derive(IntoElement)]
pub struct Lcd {
    pub(crate) id: ElementId,
    pub(crate) text: SharedString,
    pub(crate) min_chars: usize,
    pub(crate) style: LcdStyle,
    pub(crate) size: LcdSize,
    pub(crate) face: Option<Size<Pixels>>,
    pub(crate) tooltip: Option<SharedString>,
    pub(crate) label: Option<SharedString>,
    pub(crate) tab_stop: bool,
    pub(crate) flush: bool,
    pub(crate) on_drag: Option<StepHandler>,
    pub(crate) on_step: Option<StepHandler>,
}

impl Lcd {
    /// A display showing `text`.
    pub fn new(id: impl Into<ElementId>, text: SharedString) -> Self {
        Self {
            id: id.into(),
            text,
            min_chars: 0,
            style: LcdStyle::default(),
            size: LcdSize::default(),
            face: None,
            tooltip: None,
            label: None,
            tab_stop: true,
            flush: false,
            on_drag: None,
            on_step: None,
        }
    }

    /// Reserves width for this many characters.
    pub fn min_chars(mut self, min_chars: usize) -> Self {
        self.min_chars = min_chars;
        self
    }

    /// Slate or pale face.
    pub fn style(mut self, style: LcdStyle) -> Self {
        self.style = style;
        self
    }

    /// Regular or compact height.
    pub fn size(mut self, size: LcdSize) -> Self {
        self.size = size;
        self
    }

    /// Gives the face a fixed size with the digits at its right end, for a
    /// column of displays. The digits keep the size set with `size`.
    pub fn face(mut self, face: Size<Pixels>) -> Self {
        self.face = Some(face);
        self
    }

    /// Text shown on hover.
    pub fn tip(mut self, tooltip: impl Into<SharedString>) -> Self {
        self.tooltip = Some(tooltip.into());
        self
    }

    /// Name a screen reader speaks. Defaults to the hover text.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Whether Tab stops here. Defaults to true.
    pub fn tab_stop(mut self, tab_stop: bool) -> Self {
        self.tab_stop = tab_stop;
        self
    }

    /// Only the digits, set right, without a face, outline or padding. For
    /// displays that share one recess.
    pub fn flush(mut self) -> Self {
        self.flush = true;
        self
    }

    /// Called with signed steps from a vertical drag.
    pub fn on_drag(mut self, handler: impl Fn(i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_drag = Some(Rc::new(handler));
        self
    }

    /// Called with +1 or -1 for edge clicks and arrow keys, and with more
    /// steps for Page Up and Page Down.
    pub fn on_step(mut self, handler: impl Fn(i32, &mut Window, &mut App) + 'static) -> Self {
        self.on_step = Some(Rc::new(handler));
        self
    }
}
