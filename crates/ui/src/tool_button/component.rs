//! Tool button rendering.

use gpui::component::{Icon, tooltip::Tooltip};
use gpui::{
    AnyElement, App, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, StatefulInteractiveElement as _, Styled as _, Window, div, px,
};

use super::{
    config::*,
    paint::look,
    types::{ToolButton, ToolGlyph, ToolStyle},
};
use crate::fl_icon::FlGlyph;
use crate::theme::theme;

fn glyph(glyph: ToolGlyph, color: Hsla, size: Pixels) -> AnyElement {
    match glyph {
        ToolGlyph::Lucide(icon) => Icon::new(icon)
            .size(size)
            .text_color(color)
            .into_any_element(),
        ToolGlyph::Fl(icon) => FlGlyph::new(icon)
            .size(size)
            .color(color)
            .into_any_element(),
    }
}

impl RenderOnce for ToolButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let palette = *theme(cx);
        let look = look(palette.colors, self.style, self.active);
        let (side, icon_size) = match self.style {
            ToolStyle::Face => (palette.sizes.step_height, px(ICON_SIZE)),
            ToolStyle::Flat => (px(FLAT_SIZE), px(FLAT_ICON_SIZE)),
        };
        let mut element = div()
            .id(self.id.clone())
            .flex_shrink_0()
            .size(side)
            .rounded(px(CORNER))
            .flex()
            .items_center()
            .justify_center();
        if let Some(face) = look.face {
            element = element.bg(face);
        }
        if let Some(bevel) = look.bevel {
            element = element.border_t(px(BEVEL)).border_color(bevel);
        }
        if self.disabled {
            element = element.opacity(DISABLED_OPACITY);
        } else {
            element = element.cursor_pointer();
            if let Some(hover) = look.hover {
                element = element.hover(move |style| style.bg(hover));
            }
        }
        let mut color = self.glyph_color.unwrap_or(look.glyph);
        let hover_glyph = self.glyph_color.unwrap_or(look.hover_glyph);
        // Glyphs paint with a fixed color, so a hover tint needs its own state.
        if !self.disabled && hover_glyph != color {
            let hovered = window.use_keyed_state(self.id, cx, |_, _| false);
            if *hovered.read(cx) {
                color = hover_glyph;
            }
            element = element.on_hover(move |over, _, cx| {
                hovered.update(cx, |state, cx| {
                    if *state != *over {
                        *state = *over;
                        cx.notify();
                    }
                });
            });
        }
        element = element.child(glyph(self.glyph, color, icon_size));
        if let Some(text) = self.tooltip {
            element =
                element.tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx));
        }
        if let Some(click) = self.on_click.filter(|_| !self.disabled) {
            element = element.on_click(move |event, window, cx| click(event, window, cx));
        }
        element
    }
}
