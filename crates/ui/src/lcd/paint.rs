//! LCD digit face.

use gpui::{SharedString, Styled as _, div, px};

use super::config::*;
use crate::ThemeColors;

pub(super) fn face(min_chars: usize, text: SharedString, colors: ThemeColors) -> gpui::Div {
    use gpui::ParentElement as _;

    div()
        .h(px(HEIGHT))
        .min_w(px(
            CELL_WIDTH * min_chars.max(text.chars().count()) as f32 + PADDING * 2.0
        ))
        .px(px(PADDING))
        .rounded(px(CORNER))
        .border_1()
        .border_color(colors.grid_beat)
        .bg(colors.border)
        .font_family(FONT)
        .text_size(px(DIGIT_SIZE))
        .text_color(colors.accent)
        .flex()
        .items_center()
        .justify_center()
        .child(text)
}
