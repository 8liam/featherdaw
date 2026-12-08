//! Tool button rendering.

use gpui::component::{Icon, tooltip::Tooltip};
use gpui::{
    App, InteractiveElement as _, IntoElement, ParentElement as _, RenderOnce,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::{config::*, paint::face, types::ToolButton};
use crate::theme::theme;

impl RenderOnce for ToolButton {
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = *theme(cx);
        let (background, foreground) = face(palette.colors, self.active);
        let mut element = div()
            .id(self.id)
            .size(palette.sizes.step_height)
            .rounded(px(CORNER))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .bg(background)
            .text_color(foreground)
            .child(Icon::new(self.icon).size(px(ICON_SIZE)));
        // The active face keeps its accent; hovering it used to grey it out.
        if !self.active {
            element = element.hover(|style| style.bg(palette.colors.step_off));
        }
        if let Some(text) = self.tooltip {
            element =
                element.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx));
        }
        if let Some(click) = self.on_click {
            element = element.on_click(move |event, window, cx| click(event, window, cx));
        }
        element
    }
}
