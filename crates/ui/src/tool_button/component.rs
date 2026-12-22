//! Tool button rendering.

use crate::TooltipExt as _;
use gpui::component::Icon;
use gpui::{
    AnyElement, App, Hsla, InteractiveElement as _, IntoElement, ParentElement as _, Pixels,
    RenderOnce, Role, StatefulInteractiveElement as _, Styled as _, Toggled, Window, div, px,
};

use super::{
    config::*,
    types::{ToolButton, ToolGlyph, ToolStyle},
};
use crate::control::{ControlExt as _, focus_line};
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
    fn render(self, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        let colors = theme(cx).colors;
        let flat = self.style == ToolStyle::Flat;
        let size = if flat { FLAT_SIZE } else { 28. };
        let solid = self.active && self.solid;
        let color = if solid {
            colors.accent_ink
        } else if self.active {
            colors.tool_active_glyph
        } else {
            self.glyph_color
                .unwrap_or(if flat { colors.text_muted } else { colors.text })
        };
        let mut element = div()
            .id(self.id)
            .flex_shrink_0()
            .h(px(size))
            .rounded(px(CORNER))
            .flex()
            .items_center()
            .justify_center()
            .child(glyph(self.glyph, color, px(ICON_SIZE)));
        if self.label
            && let Some(label) = &self.tooltip
        {
            element = element
                .px(px(7.))
                .gap(px(5.))
                .text_size(px(11.))
                .whitespace_nowrap()
                .text_color(color)
                .child(label.clone());
        } else {
            element = element.w(px(if flat { size } else { 30. }));
        }
        let face = if solid { colors.accent } else { colors.active };
        if self.active {
            element = element.bg(face);
        }
        if self.disabled {
            element = element.opacity(DISABLED_OPACITY);
        } else {
            let hover = if self.active {
                face.blend(color.opacity(0.12))
            } else {
                colors.hover
            };
            element = element
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .active(move |s| s.bg(hover.blend(color.opacity(0.18))));
        }
        if let Some(text) = self.tooltip {
            element = element.action_tip(text, self.action);
        }
        if let Some(click) = self.on_click.filter(|_| !self.disabled) {
            element = element
                .control(Role::Button, cx)
                .on_click(move |event, window, cx| click(event, window, cx));
            if solid {
                // The accent line would vanish on the accent face.
                element = element.focus_visible(|style| focus_line(style, color));
            }
        }
        if self.active {
            element = element.aria_toggled(Toggled::True);
        }
        element
    }
}
