//! A channel's loop: the lane notes that repeat, and lengths in bars and
//! beats.

use crate::project::Channel;
use crate::time::{
    Tick, TimeSignature, step_to_tick, tick_to_bar_beat, tick_to_step, ticks_per_bar,
    ticks_per_signature_beat, ticks_per_step,
};

use super::transform::channel_steps;

/// How often `channel`'s lane repeats in a pattern `length` long: its loop
/// length when it sets one shorter than the pattern.
pub fn channel_loop(channel: &Channel, length: Tick) -> Option<Tick> {
    channel.loop_steps?;
    let pattern = u32::try_from(length.0.div_ceil(ticks_per_step().0)).unwrap_or(u32::MAX);
    let every = step_to_tick(u64::from(channel_steps(channel, pattern)));
    (every < length && every > Tick::ZERO).then_some(every)
}

/// Every start at which a note at `start` plays in a pattern `length` long
/// whose lane loops at `every`. Without a loop that is `start` alone; a note
/// past the loop never plays.
pub fn loop_starts(start: Tick, every: Option<Tick>, length: Tick) -> impl Iterator<Item = Tick> {
    let passes = match every {
        None => 1,
        Some(every) if start < every => length.0.saturating_sub(start.0).div_ceil(every.0.max(1)),
        Some(_) => 0,
    };
    let every = every.unwrap_or(Tick::ZERO).0;
    (0..passes).map(move |pass| Tick(start.0.saturating_add(every.saturating_mul(pass))))
}

/// Steps in one bar of `signature`, rounded up to whole steps.
pub fn steps_per_bar(signature: TimeSignature) -> u32 {
    whole_steps(ticks_per_bar(signature))
}

/// Steps in one beat of `signature`, rounded up to whole steps.
pub fn steps_per_signature_beat(signature: TimeSignature) -> u32 {
    whole_steps(ticks_per_signature_beat(signature))
}

fn whole_steps(ticks: Tick) -> u32 {
    u32::try_from(ticks.0.div_ceil(ticks_per_step().0))
        .unwrap_or(u32::MAX)
        .max(1)
}

/// `steps` as FL's Bar:Beat:Step length, such as 1:0:0 for one bar.
pub fn bar_beat_step(steps: u32, signature: TimeSignature) -> String {
    let at = tick_to_bar_beat(step_to_tick(u64::from(steps)), signature);
    format!("{}:{}:{}", at.bar, at.beat, tick_to_step(Tick(at.tick)))
}
