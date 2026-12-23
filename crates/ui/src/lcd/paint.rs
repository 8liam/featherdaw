//! LCD digit face.

use gpui::{Hsla, Pixels, SharedString, Size, Styled as _, div, px};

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

/// Digits alone, in cells as wide as those of [`face`].
pub(super) fn digits(
    min_chars: usize,
    text: SharedString,
    style: LcdStyle,
    size: LcdSize,
    colors: ThemeColors,
) -> gpui::Div {
    let (_, cell, ..) = metrics(size);
    let chars = min_chars.max(text.chars().count()) as f32;
    face(min_chars, text, style, size, None, colors)
        .w(px(cell * chars))
        .min_w_0()
        .px_0()
        .border_0()
        .bg(gpui::transparent_black())
        .justify_end()
}

pub(super) fn face(
    min_chars: usize,
    text: SharedString,
    style: LcdStyle,
    size: LcdSize,
    fixed: Option<Size<Pixels>>,
    colors: ThemeColors,
) -> gpui::Div {
    use gpui::ParentElement as _;

    let (background, outline, digits) = look(style, colors);
    let (height, cell, padding, corner, digit_size) = metrics(size);
    let face = div().flex().items_center().px(px(padding));
    let face = match fixed {
        Some(fixed) => face
            .flex_none()
            .w(fixed.width)
            .h(fixed.height)
            .justify_end(),
        None => face.h(px(height)).justify_center().min_w(px(cell
            * min_chars.max(text.chars().count()) as f32
            + (padding + BORDER) * 2.0)),
    };
    face.rounded(px(corner))
        .border_1()
        .border_color(outline)
        .bg(background)
        .font_family(FONT)
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_size(px(digit_size))
        .text_color(digits)
        .child(text)
}
