//! Shared tint for selected tools.
use crate::ThemeColors;
use gpui::Hsla;

/// Selected surface until the palette supplies its active token.
pub fn active_fill(colors: ThemeColors) -> Hsla {
    colors.panel.blend(colors.accent.opacity(0.15))
}
