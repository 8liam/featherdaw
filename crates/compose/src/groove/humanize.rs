//! Seeded timing and velocity variation.

use studio_core::time::Tick;

use crate::config::MAX_MIDI_KEY;
use crate::feel::SALT;
use crate::note::{ComposedNote, sort_notes};
use crate::rng::Rng;

use super::config::{HUMANIZE_MIN_LENGTH, HUMANIZE_MIN_VELOCITY};
use super::types::Humanize;

const MIDI_KEYS: usize = MAX_MIDI_KEY as usize + 1;

impl Humanize {
    /// No timing or velocity change.
    pub const OFF: Self = Self {
        seed: 0,
        timing_ticks: 0,
        velocity: 0.0,
    };

    /// The same amounts with the seed mixed with `part`, so parts of one call
    /// loosen differently.
    pub fn salted(self, part: u64) -> Self {
        Self {
            seed: self.seed ^ part.wrapping_add(1).wrapping_mul(SALT),
            ..self
        }
    }
}

/// A loosened copy of the notes, sorted by start. Each note keeps its end, so
/// it never runs past a chord change or the pattern end, and never starts
/// before the end of an earlier note on the same key. Starts stop at tick 0
/// and velocities stay audible and at most 1.0.
pub fn humanize(notes: &[ComposedNote], amount: Humanize) -> Vec<ComposedNote> {
    let mut rng = Rng::new(amount.seed);
    let mut ordered = notes.to_vec();
    sort_notes(&mut ordered);
    let mut key_free = [0u64; MIDI_KEYS];
    let mut loose: Vec<ComposedNote> = ordered
        .iter()
        .map(|note| {
            let shift = rng.spread(i64::from(amount.timing_ticks));
            let change = (rng.unit() * 2.0 - 1.0) * amount.velocity.clamp(0.0, 1.0);
            let end = note.start.0.saturating_add(note.length.0);
            let latest = end.saturating_sub(HUMANIZE_MIN_LENGTH).max(note.start.0);
            let free = key_free
                .get(usize::from(note.key))
                .copied()
                .unwrap_or(0)
                .min(note.start.0);
            let start = note
                .start
                .0
                .saturating_add_signed(shift)
                .max(free)
                .min(latest);
            if let Some(slot) = key_free.get_mut(usize::from(note.key)) {
                *slot = (*slot).max(end);
            }
            let floor = HUMANIZE_MIN_VELOCITY.min(note.velocity);
            ComposedNote {
                start: Tick(start),
                length: Tick(end - start),
                velocity: (note.velocity + change).clamp(floor, 1.0),
                ..*note
            }
        })
        .collect();
    sort_notes(&mut loose);
    loose
}
