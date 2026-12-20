//! Tool button types.

use std::rc::Rc;

use gpui::assets::IconName;
use gpui::{App, ClickEvent, ElementId, Hsla, IntoElement, SharedString, Window};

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
    pub(crate) disabled: bool,
    pub(crate) glyph_color: Option<Hsla>,
    pub(crate) action: Option<Rc<dyn gpui::Action>>,
    pub(crate) label: bool,
    pub(crate) solid: bool,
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
            disabled: false,
            glyph_color: None,
            tooltip: None,
            action: None,
            label: false,
            solid: false,
            on_click: None,
        }
    }

    /// Face or flat drawing.
    pub fn style(mut self, style: ToolStyle) -> Self {
        self.style = style;
        self
    }

    /// Faded and inert: no hover, no pointer, clicks ignored. The tooltip still shows.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Paints the glyph in `color` instead of the style's glyph color.
    pub fn glyph_color(mut self, color: Hsla) -> Self {
        self.glyph_color = Some(color);
        self
    }

    /// Text shown on hover.
    pub fn tip(mut self, tooltip: SharedString) -> Self {
        self.tooltip = Some(tooltip);
        self
    }

    /// Display the tooltip name beside the icon.
    pub fn labeled(mut self, show: bool) -> Self {
        self.label = show;
        self
    }
    /// Use a solid fill for the running transport.
    pub fn solid(mut self) -> Self {
        self.solid = true;
        self
    }
    /// Resolve the shortcut when the tooltip opens.
    pub fn shortcut(mut self, action: Rc<dyn gpui::Action>) -> Self {
        self.action = Some(action);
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
