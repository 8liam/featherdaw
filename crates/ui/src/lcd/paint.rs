//! LCD digit face.

use gpui::{Hsla, SharedString, Styled as _, div, px};

use super::{
    config::*,
    types::{LcdSize, LcdStyle},
};
use crate::ThemeColors;

/// Face, outline and text colors.
fn look(style: LcdStyle, colors: ThemeColors) -> (Hsla, Hsla, Hsla) {
    match style {
        LcdStyle::Slate => (colors.lcd_face, colors.lcd_face, colors.lcd_digit),
        LcdStyle::Pale => (colors.pale_field, colors.border, colors.pale_field_ink),
    }
}

/// Height, cell width, padding, corner and digit size.
fn metrics(size: LcdSize) -> (f32, f32, f32, f32, f32) {
    match size {
        LcdSize::Regular => (HEIGHT, CELL_WIDTH, PADDING, CORNER, DIGIT_SIZE),
        LcdSize::Compact => (
            COMPACT_HEIGHT,
            COMPACT_CELL_WIDTH,
            COMPACT_PADDING,
            COMPACT_CORNER,
            COMPACT_DIGIT_SIZE,
        ),
    }
}

pub(super) fn face(
    min_chars: usize,
    text: SharedString,
    style: LcdStyle,
    size: LcdSize,
    colors: ThemeColors,
) -> gpui::Div {
    use gpui::ParentElement as _;

    let (background, outline, digits) = look(style, colors);
    let (height, cell, padding, corner, digit_size) = metrics(size);
    div()
        .h(px(height))
        .min_w(px(
            cell * min_chars.max(text.chars().count()) as f32 + (padding + BORDER) * 2.0
        ))
        .px(px(padding))
        .rounded(px(corner))
        .border_1()
        .border_color(outline)
        .bg(background)
        .font_family(FONT)
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_size(px(digit_size))
        .text_color(digits)
        .flex()
        .items_center()
        .justify_center()
        .child(text)
}
