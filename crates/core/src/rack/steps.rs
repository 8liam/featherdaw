//! Step detection.
//!
//! A step is a note one step long that is not muted. Like FL's graph editor
//! note and shift lanes, a step may play any key and start anywhere inside
//! its step, so pitching or shifting a step keeps it a step.

use crate::project::{Note, PatternLane};
use crate::time::ticks_per_step;

/// The step a note sits on when it is a step: one step long and not muted.
/// A note shifted inside a step still sits on that step.
pub fn step_cell(note: &Note) -> Option<u32> {
    let step = ticks_per_step();
    if note.length == step && !note.muted {
        u32::try_from(note.start.0 / step.0.max(1)).ok()
    } else {
        None
    }
}

/// The step a note sits on when it is a step on `root`.
pub fn step_index(note: &Note, root: u8) -> Option<u32> {
    if note.key == root {
        step_cell(note)
    } else {
        None
    }
}

/// How far a step's note starts after the start of its step, in ticks.
pub fn step_shift(note: &Note) -> u64 {
    note.start.0 % ticks_per_step().0.max(1)
}

/// Whether every note of a lane is a step and no step holds notes on two
/// keys, as a chord or a drum kit lane would. Steps may differ in key.
pub fn plain_lane(notes: &[Note]) -> bool {
    let mut previous: Option<(u32, u8)> = None;
    notes.iter().all(|note| {
        let Some(cell) = step_cell(note) else {
            return false;
        };
        let clash = previous.is_some_and(|(at, key)| at == cell && key != note.key);
        previous = Some((cell, note.key));
        !clash
    })
}

/// The key new steps play on: the first note's, or `root` for an empty lane.
pub fn lane_key(notes: &[Note], root: u8) -> u8 {
    notes.first().map_or(root, |note| note.key)
}

/// Whether a lane holds piano roll notes rather than only steps.
pub fn melodic_lane(lane: &PatternLane) -> bool {
    !lane.notes.is_empty() && !plain_lane(&lane.notes)
}
