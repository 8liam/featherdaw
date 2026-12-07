//! Piano roll note faces.

use gpui::Hsla;
use studio_core::Note;
use studio_ui::ThemeColors;

const MIN_NOTE_LIGHT: f32 = 0.42;

pub(crate) fn note_color(note: Note, selected: bool, colors: ThemeColors) -> Hsla {
    if selected {
        colors.note_selected
    } else if note.muted {
        colors.muted
    } else {
        Hsla {
            l: colors.note.l
                * (MIN_NOTE_LIGHT + (1.0 - MIN_NOTE_LIGHT) * note.velocity.clamp(0.0, 1.0)),
            ..colors.note
        }
    }
}
