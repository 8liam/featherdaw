//! Conversions between ticks, steps, beats, bars and audio frames.

use crate::config::{DEFAULT_DENOMINATOR, PPQ, QUARTERS_PER_WHOLE, STEPS_PER_BEAT};

use super::types::{Bpm, Snap, SnapRound, Tick, TimeSignature};

const SECONDS_PER_MINUTE: f64 = 60.0;
const HALF_STEP_DIVISOR: u64 = 2;
const QUARTER_STEP_DIVISOR: u64 = 4;

/// Length of one step.
pub fn ticks_per_step() -> Tick {
    Tick(u64::from(PPQ / STEPS_PER_BEAT))
}

/// Length of one beat (a quarter note).
pub fn ticks_per_beat() -> Tick {
    Tick(u64::from(PPQ))
}

/// Length of one bar in the given signature. A zero field falls back to a sane value.
pub fn ticks_per_bar(signature: TimeSignature) -> Tick {
    let denominator = match signature.denominator {
        0 => DEFAULT_DENOMINATOR,
        value => value,
    };
    let whole = u64::from(PPQ * QUARTERS_PER_WHOLE);
    let numerator = u64::from(signature.numerator.max(1));
    Tick((whole * numerator / u64::from(denominator)).max(1))
}

/// Whole steps before `tick`.
pub fn tick_to_step(tick: Tick) -> u64 {
    tick.0 / ticks_per_step().0
}

/// Start of step number `step`, counting from zero.
pub fn step_to_tick(step: u64) -> Tick {
    Tick(step.saturating_mul(ticks_per_step().0))
}

/// Whole beats before `tick`.
pub fn tick_to_beat(tick: Tick) -> u64 {
    tick.0 / ticks_per_beat().0
}

/// Start of beat number `beat`, counting from zero.
pub fn beat_to_tick(beat: u64) -> Tick {
    Tick(beat.saturating_mul(ticks_per_beat().0))
}

/// Whole bars before `tick`.
pub fn tick_to_bar(tick: Tick, signature: TimeSignature) -> u64 {
    tick.0 / ticks_per_bar(signature).0
}

/// Start of bar number `bar`, counting from zero.
pub fn bar_to_tick(bar: u64, signature: TimeSignature) -> Tick {
    Tick(bar.saturating_mul(ticks_per_bar(signature).0))
}

/// Moves `tick` onto the grid. `Snap::None` returns it unchanged.
pub fn snap_tick(tick: Tick, snap: Snap, signature: TimeSignature, round: SnapRound) -> Tick {
    let step = ticks_per_step().0;
    let grid = match snap {
        Snap::None => return tick,
        Snap::QuarterStep => step / QUARTER_STEP_DIVISOR,
        Snap::HalfStep => step / HALF_STEP_DIVISOR,
        Snap::Line | Snap::Step => step,
        Snap::Beat => ticks_per_beat().0,
        Snap::Bar => ticks_per_bar(signature).0,
    }
    .max(1);
    let offset = tick.0 % grid;
    let floor = Tick(tick.0 - offset);
    let up = match round {
        SnapRound::Floor => false,
        SnapRound::Nearest => offset >= grid.div_ceil(HALF_STEP_DIVISOR),
        SnapRound::Ceil => offset > 0,
    };
    if up {
        floor.saturating_add(Tick(grid))
    } else {
        floor
    }
}

/// Audio frames in one tick. The tempo is clamped to the valid range.
pub fn frames_per_tick(sample_rate: u32, bpm: Bpm) -> f64 {
    f64::from(sample_rate) * SECONDS_PER_MINUTE / (bpm.clamped().0 * f64::from(PPQ))
}
