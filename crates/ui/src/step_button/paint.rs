//! Step pad palette.

use gpui::Hsla;

use super::config::STEP_GROUP;
use crate::ThemeColors;

pub(super) fn pad(colors: ThemeColors, on: bool, accent: bool, index: u32) -> Hsla {
    let alternate = accent || !(index / STEP_GROUP).is_multiple_of(2);
    match (on, alternate) {
        (true, true) => colors.step_on_alt,
        (true, false) => colors.step_on,
        (false, true) => colors.step_off_alt,
        (false, false) => colors.step_off,
    }
}
