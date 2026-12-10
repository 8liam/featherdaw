//! Piano keyboard labels and key colors.

use studio_ui::ThemeColors;

const KEYS_PER_OCTAVE: u8 = 12;
const BLACK_KEYS: [u8; 5] = [1, 3, 6, 8, 10];
/// Labels of the C keys from MIDI key 0 upward.
const OCTAVE_LABELS: [&str; 11] = [
    "C-1", "C0", "C1", "C2", "C3", "C4", "C5", "C6", "C7", "C8", "C9",
];

pub(crate) fn black(key: u8) -> bool {
    BLACK_KEYS.contains(&(key % KEYS_PER_OCTAVE))
}

pub(crate) fn label(key: u8) -> Option<&'static str> {
    if key.is_multiple_of(KEYS_PER_OCTAVE) {
        OCTAVE_LABELS
            .get(usize::from(key / KEYS_PER_OCTAVE))
            .copied()
    } else {
        None
    }
}

pub(crate) fn key_color(key: u8, colors: ThemeColors) -> gpui::Hsla {
    if black(key) {
        colors.border
    } else {
        colors.text_muted
    }
}
