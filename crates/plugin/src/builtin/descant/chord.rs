//! The held notes of MIDI mode and which voice sings each.

use super::config::MAX_HELD_NOTES;
use crate::config::HARMONY_VOICES;
use crate::processor::NoteEvent;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Held {
    key: u8,
    id: Option<u32>,
    /// In fractional MIDI keys.
    pitch: f64,
}

/// Held notes in the order they started, spread over the voices. A voice
/// keeps its note while the note is held, so chord changes move as few
/// voices as possible. With more notes than voices the newest win, and a
/// released voice goes back to the newest note left without one.
#[derive(Debug, Default)]
pub(super) struct Chord {
    notes: [Option<Held>; MAX_HELD_NOTES],
    count: usize,
    voices: [Option<Held>; HARMONY_VOICES],
}

impl Chord {
    /// The pitch voice `index` sings, in MIDI keys.
    pub(super) fn voice(&self, index: usize) -> Option<f64> {
        self.voices[index].map(|held| held.pitch)
    }

    pub(super) fn clear(&mut self) {
        *self = Self::default();
    }

    /// Starts a note. A key already held keeps its voice and now ends with
    /// the new note.
    pub(super) fn press(&mut self, note: &NoteEvent, enabled: [bool; HARMONY_VOICES]) {
        self.forget(|held| held.key == note.key);
        if self.count == MAX_HELD_NOTES {
            self.notes.copy_within(1.., 0);
            self.count -= 1;
        }
        self.notes[self.count] = Some(Held {
            key: note.key,
            id: note.note_id,
            pitch: note.pitch(),
        });
        self.count += 1;
        self.assign(enabled);
    }

    /// Ends the note `note` started, by id when it has one.
    pub(super) fn release(&mut self, note: &NoteEvent, enabled: [bool; HARMONY_VOICES]) {
        self.forget(|held| held.key == note.key && held.id == note.note_id);
        self.assign(enabled);
    }

    fn forget(&mut self, matches: impl Fn(&Held) -> bool) {
        let mut kept = 0;
        for index in 0..self.count {
            let note = self.notes[index];
            if note.is_some_and(|held| !matches(&held)) {
                self.notes[kept] = note;
                kept += 1;
            }
        }
        self.notes[kept..].fill(None);
        self.count = kept;
    }

    /// Gives the newest notes to the enabled voices.
    pub(super) fn assign(&mut self, enabled: [bool; HARMONY_VOICES]) {
        let slots = enabled.iter().filter(|on| **on).count();
        let sung = &self.notes[self.count.saturating_sub(slots)..self.count];
        for (voice, on) in self.voices.iter_mut().zip(enabled) {
            *voice = voice
                .filter(|_| on)
                .and_then(|kept| sung.iter().flatten().find(|held| held.key == kept.key))
                .copied();
        }
        for held in sung.iter().flatten() {
            if self.voices.contains(&Some(*held)) {
                continue;
            }
            let free = self
                .voices
                .iter_mut()
                .zip(enabled)
                .find(|(voice, on)| *on && voice.is_none());
            if let Some((voice, _)) = free {
                *voice = Some(*held);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [bool; HARMONY_VOICES] = [true; HARMONY_VOICES];

    fn note(key: u8, id: u32) -> NoteEvent {
        NoteEvent {
            key,
            velocity: 1.0,
            channel: 0,
            note_id: Some(id),
            glide: Default::default(),
            fine_pitch: 0.0,
        }
    }

    fn keys(chord: &Chord) -> [Option<u8>; HARMONY_VOICES] {
        chord.voices.map(|voice| voice.map(|held| held.key))
    }

    #[test]
    fn voices_keep_their_notes_and_fall_back_to_held_ones() {
        let mut held = Chord::default();
        for (id, key) in [60, 64, 67, 71, 74].into_iter().enumerate() {
            held.press(&note(key, id as u32), ALL);
        }
        // Five notes, four voices: the newest took over the oldest's voice.
        assert_eq!(keys(&held), [Some(74), Some(64), Some(67), Some(71)]);
        held.release(&note(64, 1), ALL);
        assert_eq!(keys(&held), [Some(74), Some(60), Some(67), Some(71)]);
        held.clear();
        assert_eq!(keys(&held), [None; HARMONY_VOICES]);
    }

    #[test]
    fn a_repeated_key_ends_with_its_last_note() {
        let mut held = Chord::default();
        held.press(&note(60, 1), ALL);
        held.press(&note(60, 2), ALL);
        assert_eq!(keys(&held), [Some(60), None, None, None]);
        held.release(&note(60, 1), ALL);
        assert_eq!(held.voice(0), Some(60.0));
        held.release(&note(60, 2), ALL);
        assert_eq!(held.voice(0), None);
    }

    #[test]
    fn only_enabled_voices_sing() {
        let mut held = Chord::default();
        let enabled = [false, true, false, true];
        for (id, key) in [60, 64, 67].into_iter().enumerate() {
            held.press(&note(key, id as u32), enabled);
        }
        assert_eq!(keys(&held), [None, Some(67), None, Some(64)]);
        held.assign(ALL);
        assert_eq!(keys(&held), [Some(60), Some(67), None, Some(64)]);
    }

    #[test]
    fn a_detuned_note_keeps_its_fine_pitch() {
        let mut held = Chord::default();
        let mut detuned = note(60, 1);
        detuned.fine_pitch = 25.0;
        held.press(&detuned, ALL);
        assert_eq!(held.voice(0), Some(60.25));
    }
}
