//! Tool button palette.

use gpui::Hsla;

use crate::ThemeColors;

pub(super) fn face(colors: ThemeColors, active: bool) -> (Hsla, Hsla) {
    if active {
        (colors.accent, colors.border)
    } else {
        (colors.panel_header, colors.text)
    }
}
