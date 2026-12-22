//! Writes a rhythm of slices to the piano roll.

use studio_plugin::builtin::{SLICER_ID, SlicerLoop, slicer_base_key};

use super::ops::{instrument, replace_lane, set_blob, slice_note};
use super::types::{ChopOrder, ChopPattern, ChopRoll, WrittenChops};
use crate::edit::SplitMix;
use crate::error::EditError;
use crate::ids::{ChannelId, PatternId};
use crate::project::Project;
use crate::time::{Tick, ticks_per_step};

/// Cents in a semitone.
const CENTS: f64 = 100.0;
/// Repeats of a random roll at most.
const RANDOM_ROLL_REPEATS: u64 = 4;
/// Repeats per step of a random roll: thirty-seconds in 4/4.
const RANDOM_ROLL_DIVISION: u64 = 2;
/// Resolution of the random roll chance.
const CHANCE_STEPS: usize = 10_000;

/// Edits that replace the lane of `channel` in `pattern` with `chops`. Each
/// hit lasts until the next one, and a roll fills no more than that. A pitch
/// away from a slice's home gets its own key in the slicer's key map, so the
/// slicer may change too. `pattern` may be one the caller is about to add.
pub fn write_chops(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    chops: &ChopPattern,
) -> Result<WrittenChops, EditError> {
    let config = instrument(project, channel, SLICER_ID)?.clone();
    let before = SlicerLoop::from_blob(&config.state.blob).ok_or(EditError::NoSlices(channel))?;
    let base = slicer_base_key(&config.state);
    let mut layout = before.clone();
    let count = layout.starts.len();
    if let ChopOrder::Sequence(order) = &chops.order
        && let Some(slice) = order.iter().find(|slice| **slice >= count)
    {
        return Err(EditError::NoSuchSlice(*slice, count));
    }
    let (slices, random_rolls) = pick_slices(chops, count);
    let mut notes = Vec::new();
    for (hit, (start, slice)) in chops.hits.iter().zip(&slices).enumerate() {
        let end = chops.hits.get(hit + 1).copied().unwrap_or(chops.end);
        let pitch = match chops.pitches.len() {
            0 => 0.0,
            len => chops.pitches[hit % len],
        };
        let roll = chops
            .rolls
            .iter()
            .chain(&random_rolls)
            .find(|roll| roll.hit == hit);
        for (at, until, semitones) in repeats(*start, end, roll) {
            let cents = ((pitch + semitones) * CENTS).round() as i32;
            let key = layout
                .map_key(base, *slice, cents)
                .ok_or(EditError::KeyMapFull(channel))?;
            notes.push(slice_note(project, at, until, key));
        }
    }
    let count = notes.len();
    let mut edits = Vec::with_capacity(3);
    if layout != before {
        edits.push(set_blob(channel, config, layout.blob().0));
    }
    edits.extend(replace_lane(project, pattern, channel, notes));
    Ok(WrittenChops {
        edits,
        slices,
        notes: count,
    })
}

/// The slice of every hit, and the rolls a random order adds.
fn pick_slices(chops: &ChopPattern, count: usize) -> (Vec<usize>, Vec<ChopRoll>) {
    let hits = chops.hits.len();
    match &chops.order {
        ChopOrder::Original => ((0..count).cycle().take(hits).collect(), Vec::new()),
        ChopOrder::Sequence(order) => (order.iter().copied().cycle().take(hits).collect(), vec![]),
        ChopOrder::Random { seed, roll_chance } => {
            let mut random = SplitMix(*seed);
            let mut slices: Vec<usize> = Vec::with_capacity(hits);
            let mut rolls = Vec::new();
            for hit in 0..hits {
                let slice = match slices.last() {
                    // Step past the last slice instead of trying again.
                    Some(last) if count > 1 => (last + 1 + random.below(count - 1)) % count,
                    _ => random.below(count),
                };
                slices.push(slice);
                let end = chops.hits.get(hit + 1).copied().unwrap_or(chops.end);
                let step = Tick(ticks_per_step().0 / RANDOM_ROLL_DIVISION);
                let room =
                    (end.saturating_sub(chops.hits[hit]).0 / step.0).min(RANDOM_ROLL_REPEATS);
                let chance = (f64::from(*roll_chance) * CHANCE_STEPS as f64) as usize;
                if random.below(CHANCE_STEPS) < chance && room > 1 {
                    rolls.push(ChopRoll {
                        hit,
                        repeats: room as u32,
                        step,
                        semitones: 0.0,
                    });
                }
            }
            (slices, rolls)
        }
    }
}

/// Start, end and semitones of every note of a hit from `start` to `end`.
/// The last repeat rings until the hit ends.
fn repeats(start: Tick, end: Tick, roll: Option<&ChopRoll>) -> Vec<(Tick, Tick, f64)> {
    let Some(roll) = roll else {
        return vec![(start, end, 0.0)];
    };
    let starts: Vec<Tick> = (0..u64::from(roll.repeats.max(1)))
        .map(|repeat| start.saturating_add(Tick(repeat * roll.step.0)))
        .take_while(|at| *at < end)
        .collect();
    starts
        .iter()
        .enumerate()
        .map(|(repeat, at)| {
            let until = starts.get(repeat + 1).copied().unwrap_or(end);
            (*at, until, repeat as f64 * roll.semitones)
        })
        .collect()
}
