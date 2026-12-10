//! Seeded timing and velocity variation.

use studio_core::time::Tick;

use crate::note::{ComposedNote, sort_notes};
use crate::rng::Rng;

use super::types::Humanize;

/// A loosened copy of the notes, sorted by start. Starts stop at tick 0 and
/// velocities stay in 0.0 ..= 1.0.
pub fn humanize(notes: &[ComposedNote], amount: Humanize) -> Vec<ComposedNote> {
    let mut rng = Rng::new(amount.seed);
    let mut loose: Vec<ComposedNote> = notes
        .iter()
        .map(|note| {
            let shift = rng.spread(i64::from(amount.timing_ticks));
            let change = (rng.unit() * 2.0 - 1.0) * amount.velocity.clamp(0.0, 1.0);
            ComposedNote {
                start: Tick(note.start.0.saturating_add_signed(shift)),
                velocity: (note.velocity + change).clamp(0.0, 1.0),
                ..*note
            }
        })
        .collect();
    sort_notes(&mut loose);
    loose
}
