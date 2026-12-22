//! Notes a scale allows, as a mask of pitch classes: the nearest one to a
//! pitch, and steps along the scale.

/// Pitch classes in an octave.
pub(in crate::builtin) const PITCH_CLASSES: usize = 12;
/// Semitones a pitch must move past the midpoint before its note changes, so
/// a note held between two others does not flutter.
const NOTE_HYSTERESIS: f64 = 0.15;
/// Notes looked at on each side of a pitch when searching the scale.
const NOTE_SEARCH: i32 = 7;

/// Allowed pitch classes, C first.
pub(in crate::builtin) type ScaleMask = [bool; PITCH_CLASSES];

fn allows(mask: &ScaleMask, note: i32) -> bool {
    mask[note.rem_euclid(PITCH_CLASSES as i32) as usize]
}

/// The allowed note nearest `pitch` (in MIDI keys), keeping `current` unless
/// another is clearly nearer. `None` when no note is allowed.
pub(in crate::builtin) fn nearest_note(
    mask: &ScaleMask,
    pitch: f64,
    current: Option<i32>,
) -> Option<i32> {
    let center = pitch.round() as i32;
    let best = (center - NOTE_SEARCH..=center + NOTE_SEARCH)
        .filter(|note| allows(mask, *note))
        .min_by(|a, b| {
            (f64::from(*a) - pitch)
                .abs()
                .total_cmp(&(f64::from(*b) - pitch).abs())
        })?;
    Some(match current {
        Some(current)
            if allows(mask, current)
                && (f64::from(current) - pitch).abs()
                    <= (f64::from(best) - pitch).abs() + NOTE_HYSTERESIS =>
        {
            current
        }
        _ => best,
    })
}

/// The allowed note `degrees` scale steps above `note` (below when
/// negative): 2 is a third in a seven-note scale. An empty mask has no
/// steps, so `note` stays.
pub(in crate::builtin) fn step_note(mask: &ScaleMask, note: i32, degrees: i32) -> i32 {
    if !mask.contains(&true) {
        return note;
    }
    let mut at = note;
    for _ in 0..degrees.unsigned_abs() {
        at += degrees.signum();
        while !allows(mask, at) {
            at += degrees.signum();
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C major.
    const MAJOR: ScaleMask = [
        true, false, true, false, true, true, false, true, false, true, false, true,
    ];

    #[test]
    fn steps_follow_the_scale() {
        // Thirds in C major: C to E is four semitones, D to F three.
        assert_eq!(step_note(&MAJOR, 60, 2), 64);
        assert_eq!(step_note(&MAJOR, 62, 2), 65);
        assert_eq!(step_note(&MAJOR, 60, -2), 57);
        assert_eq!(step_note(&MAJOR, 60, 7), 72);
        assert_eq!(step_note(&MAJOR, 60, 0), 60);
        assert_eq!(step_note(&[false; PITCH_CLASSES], 60, 2), 60);
    }

    #[test]
    fn the_nearest_note_sticks_until_another_is_clearly_nearer() {
        assert_eq!(nearest_note(&MAJOR, 61.2, None), Some(62));
        assert_eq!(nearest_note(&MAJOR, 61.05, Some(60)), Some(60));
        assert_eq!(nearest_note(&MAJOR, 61.2, Some(60)), Some(62));
        assert_eq!(nearest_note(&[false; PITCH_CLASSES], 60.0, None), None);
    }
}
