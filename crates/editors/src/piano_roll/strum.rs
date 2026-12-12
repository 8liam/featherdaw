//! Strum: spreads the notes of each chord in time, lowest key first.

use std::collections::BTreeMap;

use studio_core::{Note, Tick};

/// Delays each chord note by `step` per key below it, keeping its end where it
/// was (but at least one tick long). A chord is notes sharing a start.
/// Returns only the notes that changed.
pub(crate) fn strum(notes: &[Note], step: Tick) -> Vec<Note> {
    let mut chords: BTreeMap<Tick, Vec<Note>> = BTreeMap::new();
    for note in notes {
        chords.entry(note.start).or_default().push(*note);
    }
    chords
        .into_values()
        .flat_map(|mut chord| {
            chord.sort_by_key(|note| (note.key, note.id));
            chord
                .into_iter()
                .enumerate()
                .filter_map(move |(index, note)| {
                    let delay = step.0.saturating_mul(index as u64);
                    let end = note.start.0.saturating_add(note.length.0);
                    let start = note.start.0.saturating_add(delay);
                    let changed = Note {
                        start: Tick(start),
                        length: Tick(end.saturating_sub(start).max(1)),
                        ..note
                    };
                    (changed != note).then_some(changed)
                })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{NoteExpression, NoteId};

    fn note(id: u64, start: u64, key: u8) -> Note {
        Note {
            id: NoteId(id),
            start: Tick(start),
            length: Tick(96),
            key,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: NoteExpression::default(),
        }
    }

    #[test]
    fn chord_notes_spread_upward_and_keep_their_ends() {
        let chord = [note(1, 0, 67), note(2, 0, 60), note(3, 0, 64)];
        let strummed = strum(&chord, Tick(6));
        let by_id = |id| strummed.iter().find(|n| n.id == NoteId(id)).copied();
        assert_eq!(by_id(2), None, "the lowest note stays");
        assert_eq!(
            by_id(3).map(|n| (n.start, n.length)),
            Some((Tick(6), Tick(90)))
        );
        assert_eq!(
            by_id(1).map(|n| (n.start, n.length)),
            Some((Tick(12), Tick(84)))
        );
    }

    #[test]
    fn single_notes_and_separate_chords_are_independent() {
        let notes = [note(1, 0, 60), note(2, 96, 60), note(3, 96, 64)];
        let strummed = strum(&notes, Tick(6));
        assert_eq!(strummed.len(), 1);
        assert_eq!(strummed[0].id, NoteId(3));
        assert_eq!(strummed[0].start, Tick(102));
    }
}
