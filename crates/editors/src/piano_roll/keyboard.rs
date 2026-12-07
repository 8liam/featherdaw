//! Piano keyboard labels and key colors.

use studio_ui::ThemeColors;

const KEYS_PER_OCTAVE: u8 = 12;
const BLACK_KEYS: [u8; 5] = [1, 3, 6, 8, 10];
const OCTAVE_ZERO: i16 = -1;

pub(crate) fn black(key: u8) -> bool {
    BLACK_KEYS.contains(&(key % KEYS_PER_OCTAVE))
}

pub(crate) fn label(key: u8) -> Option<String> {
    key.is_multiple_of(KEYS_PER_OCTAVE)
        .then(|| format!("C{}", i16::from(key / KEYS_PER_OCTAVE) + OCTAVE_ZERO))
}

pub(crate) fn key_color(key: u8, colors: ThemeColors) -> gpui::Hsla {
    if black(key) {
        colors.border
    } else {
        colors.text_muted
    }
}
