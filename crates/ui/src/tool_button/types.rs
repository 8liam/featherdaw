//! Tool button types.

use std::rc::Rc;

use gpui::assets::IconName;
use gpui::{App, ClickEvent, ElementId, IntoElement, SharedString, Window};

use crate::fl_icon::FlIcon;

/// Called on click.
pub type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// The glyph a tool button shows.
#[derive(Debug, Clone)]
pub enum ToolGlyph {
    /// A Lucide icon from the asset bundle.
    Lucide(IconName),
    /// An openstudio glyph.
    Fl(FlIcon),
}

impl From<IconName> for ToolGlyph {
    fn from(icon: IconName) -> Self {
        Self::Lucide(icon)
    }
}

impl From<gpui::component::IconName> for ToolGlyph {
    fn from(icon: gpui::component::IconName) -> Self {
        Self::Lucide(icon.into())
    }
}

impl From<FlIcon> for ToolGlyph {
    fn from(icon: FlIcon) -> Self {
        Self::Fl(icon)
    }
}

/// How a tool button is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ToolStyle {
    /// Rounded dark face with a light top bevel; active fills orange.
    #[default]
    Face,
    /// Glyph only, for panel title bars; active turns the glyph yellow.
    Flat,
}

/// An icon button with an active state.
#[derive(IntoElement)]
pub struct ToolButton {
    pub(crate) id: ElementId,
    pub(crate) glyph: ToolGlyph,
    pub(crate) active: bool,
    pub(crate) style: ToolStyle,
    pub(crate) tooltip: Option<SharedString>,
    pub(crate) on_click: Option<ClickHandler>,
}

impl ToolButton {
    /// A button showing `glyph`, a Lucide `IconName` or an `FlIcon`.
    pub fn new(id: impl Into<ElementId>, glyph: impl Into<ToolGlyph>, active: bool) -> Self {
        Self {
            id: id.into(),
            glyph: glyph.into(),
            active,
            style: ToolStyle::default(),
            tooltip: None,
            on_click: None,
        }
    }

    /// Face or flat drawing.
    pub fn style(mut self, style: ToolStyle) -> Self {
        self.style = style;
        self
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
