//! Step detection.

use studio_core::time::ticks_per_step;
use studio_core::{Note, PatternLane};

/// The step a note sits on when it is a plain step: on `root`, one step
/// long, on the step grid and not muted.
pub fn step_index(note: &Note, root: u8) -> Option<u32> {
    let step = ticks_per_step();
    if note.key == root && note.length == step && note.start.0.is_multiple_of(step.0) && !note.muted
    {
        u32::try_from(note.start.0 / step.0).ok()
    } else {
        None
    }
}

/// Whether every note of a lane is a plain step on the lane's key.
pub fn plain_lane(notes: &[Note], root: u8) -> bool {
    let key = lane_key(notes, root);
    notes.iter().all(|note| step_index(note, key).is_some())
}

/// The key steps play on: the first note's, or `root` for an empty lane.
pub fn lane_key(notes: &[Note], root: u8) -> u8 {
    notes.first().map_or(root, |note| note.key)
}

/// Whether a lane holds piano roll notes rather than only steps. The root
/// key does not matter: a lane with notes takes its key from the first one.
pub fn melodic_lane(lane: &PatternLane) -> bool {
    lane.notes
        .first()
        .is_some_and(|first| !plain_lane(&lane.notes, first.key))
}
