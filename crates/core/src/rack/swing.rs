//! Playback timing: global swing plays off-beat steps late, and a channel's
//! time shift plays all its notes late.

use crate::config::{SWING_MAX, SWING_MAX_DELAY};
use crate::time::{Tick, ticks_per_step};

/// Where a note that starts at `start` plays with `swing` applied. Notes on
/// an odd step of the step grid move later by up to `SWING_MAX_DELAY` of a
/// step; every other note keeps its start.
pub fn swung_start(start: Tick, swing: f32) -> Tick {
    let step = ticks_per_step().0;
    let amount = if swing.is_finite() {
        swing.clamp(0.0, SWING_MAX) / SWING_MAX
    } else {
        0.0
    };
    if amount <= 0.0 || !start.0.is_multiple_of(step) || (start.0 / step).is_multiple_of(2) {
        return start;
    }
    let delay = (step as f32 * SWING_MAX_DELAY * amount).round() as u64;
    Tick(start.0.saturating_add(delay))
}

/// Where a note that would play at `start` plays with a channel `shift` of
/// 0 to 1 step (FL's channel Time Shift), in a pattern `length` long. It
/// never leaves the pattern, where it would not play.
pub fn shifted_start(start: Tick, shift: f32, length: Tick) -> Tick {
    let delay = (ticks_per_step().0 as f32 * shift.clamp(0.0, 1.0)).round() as u64;
    let last = length.0.saturating_sub(1).max(start.0);
    Tick(start.0.saturating_add(delay).min(last))
}
