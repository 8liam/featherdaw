//! Step pad palette.

use gpui::Hsla;

use super::config::STEP_GROUP;
use crate::ThemeColors;

/// Shared face for individual buttons and the rack canvas.
pub fn pad(colors: ThemeColors, on: bool, accent: bool, index: u32) -> Hsla {
    let alternate = accent || !(index / STEP_GROUP).is_multiple_of(2);
    let face = match (on, alternate) {
        (true, true) => colors.step_on_alt,
        (true, false) => colors.step_on,
        (false, true) => colors.step_off_alt,
        (false, false) => colors.step_off,
    };
    if !on && colors.panel.l > colors.text.l {
        face.blend(colors.text_muted.opacity(0.12))
    } else {
        face
    }
}
