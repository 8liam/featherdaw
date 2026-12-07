//! Step pad palette.

use gpui::Hsla;
use studio_core::config::STEPS_PER_BEAT;

use super::config::ALT_HIGHLIGHT;
use crate::ThemeColors;

pub(super) fn pad(colors: ThemeColors, on: bool, accent: bool, index: u32) -> Hsla {
    let alternate = accent || !(index / STEPS_PER_BEAT).is_multiple_of(2);
    match (on, alternate) {
        (true, true) => Hsla {
            l: colors.step_on.l * ALT_HIGHLIGHT,
            ..colors.step_on
        },
        (true, false) => colors.step_on,
        (false, true) => colors.step_off_alt,
        (false, false) => colors.step_off,
    }
}
