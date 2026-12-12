//! Tool button palette.

use gpui::Hsla;

use super::types::ToolStyle;
use crate::ThemeColors;

/// Face, hovered face, top bevel and glyph colors.
pub(super) struct Look {
    pub(super) face: Option<Hsla>,
    pub(super) hover: Option<Hsla>,
    pub(super) bevel: Option<Hsla>,
    pub(super) glyph: Hsla,
    pub(super) hover_glyph: Hsla,
}

pub(super) fn look(colors: ThemeColors, style: ToolStyle, active: bool) -> Look {
    match (style, active) {
        (ToolStyle::Face, true) => Look {
            face: Some(colors.accent),
            hover: None,
            bevel: Some(colors.accent),
            glyph: colors.accent_ink,
            hover_glyph: colors.accent_ink,
        },
        (ToolStyle::Face, false) => Look {
            face: Some(colors.tool_face),
            hover: Some(colors.hover),
            bevel: Some(colors.tool_bevel),
            glyph: colors.text,
            hover_glyph: colors.text,
        },
        (ToolStyle::Flat, true) => Look {
            face: None,
            hover: None,
            bevel: None,
            glyph: colors.tool_active_glyph,
            hover_glyph: colors.tool_active_glyph,
        },
        (ToolStyle::Flat, false) => Look {
            face: None,
            hover: None,
            bevel: None,
            glyph: colors.text_muted,
            hover_glyph: colors.text,
        },
    }
}
