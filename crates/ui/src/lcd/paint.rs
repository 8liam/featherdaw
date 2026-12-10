//! LCD digit face.

use gpui::{Hsla, SharedString, Styled as _, div, px};

use super::{config::*, types::LcdStyle};
use crate::ThemeColors;

/// Face, outline and text colors.
fn look(style: LcdStyle, colors: ThemeColors) -> (Hsla, Hsla, Hsla) {
    match style {
        LcdStyle::Slate => (colors.lcd_face, colors.border, colors.lcd_digit),
        LcdStyle::Pale => (colors.pale_field, colors.border, colors.pale_field_ink),
    }
}

pub(super) fn face(
    min_chars: usize,
    text: SharedString,
    style: LcdStyle,
    colors: ThemeColors,
) -> gpui::Div {
    use gpui::ParentElement as _;

    let (background, outline, digits) = look(style, colors);
    div()
        .h(px(HEIGHT))
        .min_w(px(
            CELL_WIDTH * min_chars.max(text.chars().count()) as f32 + PADDING * 2.0
        ))
        .px(px(PADDING))
        .rounded(px(CORNER))
        .border_1()
        .border_color(outline)
        .bg(background)
        .font_family(FONT)
        .text_size(px(DIGIT_SIZE))
        .text_color(digits)
        .flex()
        .items_center()
        .justify_center()
        .child(text)
}
