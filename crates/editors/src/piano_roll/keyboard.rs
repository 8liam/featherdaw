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

/// Names of the twelve keys of an octave, from C.
const KEY_NAMES: [&str; 12] = [
    "C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B",
];

/// Name of `key`, such as "C4" or "F#3", matching the keyboard labels
/// (MIDI key 60 is C4).
pub(crate) fn note_name(key: u8) -> String {
    let name = KEY_NAMES[usize::from(key % KEYS_PER_OCTAVE)];
    let octave = i32::from(key / KEYS_PER_OCTAVE) - 1;
    format!("{name}{octave}")
}

pub(crate) fn key_color(key: u8, colors: ThemeColors) -> gpui::Hsla {
    if black(key) {
        colors.black_key
    } else {
        colors.white_key
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_names_match_the_keyboard_labels() {
        assert_eq!(note_name(60), "C4");
        assert_eq!(Some(note_name(60).as_str()), label(60));
        assert_eq!(note_name(0), "C-1");
        assert_eq!(note_name(54), "F#3");
        assert_eq!(note_name(127), "G9");
    }
}
