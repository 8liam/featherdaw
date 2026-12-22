//! Note Properties dialog fields: formatting, parsing and applying an edit to
//! the whole selection, as FL's dialog does.

use studio_core::{Glide, NOTE_COLOR_GROUPS, Note, NoteColor, Tick};

use super::config::{
    GLIDE_OFF_TEXT, GLIDE_PORTA_TEXT, GLIDE_SLIDE_TEXT, MAX_KEY, PROPERTY_COLOR, PROPERTY_GLIDE,
    PROPERTY_KEY, PROPERTY_LENGTH, PROPERTY_MOD_X, PROPERTY_MOD_Y, PROPERTY_PAN, PROPERTY_RELEASE,
    PROPERTY_START, PROPERTY_VELOCITY,
};

/// Dialog labels in field order.
pub(crate) const LABELS: [&str; 10] = [
    PROPERTY_START,
    PROPERTY_LENGTH,
    PROPERTY_KEY,
    PROPERTY_VELOCITY,
    PROPERTY_PAN,
    PROPERTY_RELEASE,
    PROPERTY_MOD_X,
    PROPERTY_MOD_Y,
    PROPERTY_GLIDE,
    PROPERTY_COLOR,
];

/// The note's fields as dialog text, in `LABELS` order. Color groups show 1 to 16.
pub(crate) fn format(note: &Note) -> [String; 10] {
    [
        note.start.0.to_string(),
        note.length.0.to_string(),
        note.key.to_string(),
        note.velocity.to_string(),
        note.pan.to_string(),
        note.expr.release.to_string(),
        note.expr.mod_x.to_string(),
        note.expr.mod_y.to_string(),
        glide_text(note.expr.glide).to_owned(),
        (u16::from(note.expr.color.0) + 1).to_string(),
    ]
}

fn glide_text(glide: Glide) -> &'static str {
    match glide {
        Glide::Off => GLIDE_OFF_TEXT,
        Glide::Slide => GLIDE_SLIDE_TEXT,
        Glide::Portamento => GLIDE_PORTA_TEXT,
    }
}

fn parse_glide(text: &str) -> Option<Glide> {
    let text = text.trim();
    [Glide::Off, Glide::Slide, Glide::Portamento]
        .into_iter()
        .find(|glide| glide_text(*glide).eq_ignore_ascii_case(text))
}

fn unit(text: &str) -> Option<f32> {
    text.trim()
        .parse::<f32>()
        .ok()
        .filter(|value| (0.0..=1.0).contains(value))
}

/// `note` with the dialog values, or `None` when any field is invalid.
pub(crate) fn parse(note: Note, values: &[impl AsRef<str>]) -> Option<Note> {
    let values: Vec<&str> = values.iter().map(AsRef::as_ref).collect();
    let [
        start,
        length,
        key,
        velocity,
        pan,
        release,
        mod_x,
        mod_y,
        glide,
        color,
    ] = values.as_slice()
    else {
        return None;
    };
    let length = length
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|length| *length > 0)?;
    let key = key
        .trim()
        .parse::<u8>()
        .ok()
        .filter(|key| *key <= MAX_KEY)?;
    let pan = pan
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|pan| (-1.0..=1.0).contains(pan))?;
    let color = color
        .trim()
        .parse::<u8>()
        .ok()
        .filter(|color| (1..=NOTE_COLOR_GROUPS).contains(color))?;
    let mut edited = note;
    edited.start = Tick(start.trim().parse::<u64>().ok()?);
    edited.length = Tick(length);
    edited.key = key;
    edited.velocity = unit(velocity)?;
    edited.pan = pan;
    edited.expr.release = unit(release)?;
    edited.expr.mod_x = unit(mod_x)?;
    edited.expr.mod_y = unit(mod_y)?;
    edited.expr.glide = parse_glide(glide)?;
    edited.expr.color = NoteColor::new(color - 1);
    Some(edited)
}

/// Applies the fields that changed between `original` and `edited` to
/// another selected note. Start and key move by the same amount; the rest
/// take the edited value.
pub(crate) fn apply(original: &Note, edited: &Note, other: &Note) -> Note {
    let mut note = other.clone();
    let start_shift = i128::from(edited.start.0) - i128::from(original.start.0);
    note.start =
        Tick((i128::from(other.start.0) + start_shift).clamp(0, i128::from(u64::MAX)) as u64);
    let key_shift = i16::from(edited.key) - i16::from(original.key);
    note.key = (i16::from(other.key) + key_shift).clamp(0, i16::from(MAX_KEY)) as u8;
    if edited.length != original.length {
        note.length = edited.length;
    }
    if edited.velocity != original.velocity {
        note.velocity = edited.velocity;
    }
    if edited.pan != original.pan {
        note.pan = edited.pan;
    }
    let (from, to) = (&original.expr, &edited.expr);
    if to.release != from.release {
        note.expr.release = to.release;
    }
    if to.mod_x != from.mod_x {
        note.expr.mod_x = to.mod_x;
    }
    if to.mod_y != from.mod_y {
        note.expr.mod_y = to.mod_y;
    }
    if to.glide != from.glide {
        note.expr.glide = to.glide;
    }
    if to.color != from.color {
        note.expr.color = to.color;
    }
    note
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{NoteExpression, NoteId};

    fn note(id: u64, start: u64, key: u8) -> Note {
        Note {
            id: NoteId(id),
            start: Tick(start),
            length: Tick(24),
            key,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: NoteExpression::default(),
        }
    }

    #[test]
    fn formatted_fields_parse_back_unchanged() {
        let mut original = note(1, 48, 64);
        original.expr.glide = Glide::Portamento;
        original.expr.color = NoteColor::new(15);
        let values = format(&original).map(String::from);
        assert_eq!(parse(original.clone(), &values), Some(original));
    }

    #[test]
    fn invalid_fields_are_rejected() {
        let original = note(1, 0, 60);
        for (index, bad) in [
            (1, "0"),
            (2, "128"),
            (3, "1.5"),
            (4, "-2"),
            (8, "bend"),
            (9, "17"),
        ] {
            let mut values = format(&original).map(String::from);
            values[index] = bad.to_owned();
            assert_eq!(
                parse(original.clone(), &values),
                None,
                "field {index} = {bad}"
            );
        }
    }

    #[test]
    fn only_changed_fields_reach_the_rest_of_the_selection() {
        let original = note(1, 96, 60);
        let mut edited = original.clone();
        edited.start = Tick(120);
        edited.key = 62;
        edited.expr.glide = Glide::Slide;
        let mut other = note(2, 0, 70);
        other.velocity = 0.3;
        let applied = apply(&original, &edited, &other);
        assert_eq!((applied.start, applied.key), (Tick(24), 72));
        assert_eq!(applied.expr.glide, Glide::Slide);
        assert_eq!(applied.velocity, 0.3);
        assert_eq!(applied.length, other.length);
    }
}
