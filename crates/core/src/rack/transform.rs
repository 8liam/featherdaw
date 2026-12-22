//! Shift, reverse and randomize the steps of one lane, and the step count a
//! channel loops over.

use crate::config::MIDI_KEY_MAX;
use crate::edit::Edit;
use crate::error::EditError;
use crate::ids::{ChannelId, PatternId};
use crate::project::{Channel, Note, NoteExpression, Project};
use crate::time::{Tick, step_to_tick, ticks_per_step};

use super::ops::{channel_root_key, pattern_steps};
use super::steps::{lane_key, step_index, step_shift};

/// What `transform_steps` does to a lane's steps.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StepTransform {
    /// Moves every step by `by` steps, wrapping around the lane's steps.
    Shift(i64),
    /// Plays the steps back to front.
    Reverse,
    /// Replaces the steps with a fresh pattern: each step is on with
    /// `density` (0 to 1) odds, drawn from `seed`, so a seed always gives
    /// the same steps.
    Randomize {
        /// Random seed.
        seed: u64,
        /// Share of steps turned on, 0 to 1.
        density: f32,
        /// Velocity of the new steps, 0 to 1.
        velocity: f32,
    },
}

/// Steps `channel` plays in a pattern of `pattern_steps`: its loop length
/// when shorter, else the pattern's.
pub fn channel_steps(channel: &Channel, pattern_steps: u32) -> u32 {
    channel
        .loop_steps
        .map_or(pattern_steps, |steps| steps.clamp(1, pattern_steps.max(1)))
}

/// Edits that shift, reverse or randomize the steps of one lane on `key`
/// (default the lane's key), inside the steps the channel plays. Notes
/// that are not steps on that key stay.
pub fn transform_steps(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    transform: StepTransform,
    key: Option<u8>,
) -> Result<Vec<Edit>, EditError> {
    let found_channel = project
        .channel(channel)
        .ok_or(EditError::ChannelNotFound(channel))?;
    let root = channel_root_key(&found_channel.kind);
    let found = project
        .pattern(pattern)
        .ok_or(EditError::PatternNotFound(pattern))?;
    let count = channel_steps(found_channel, pattern_steps(found, project.time_signature));
    let notes = found.lane(channel).map_or(&[][..], |lane| &lane.notes);
    let key = key.map_or_else(|| lane_key(notes, root), |key| key.min(MIDI_KEY_MAX));
    let steps = notes
        .iter()
        .filter_map(|note| step_index(note, key).map(|step| (step, note.clone())))
        .filter(|(step, _)| *step < count)
        .collect::<Vec<_>>();
    let place = |note: &mut Note, step: u32| {
        note.start = step_to_tick(u64::from(step)).saturating_add(Tick(step_shift(note)));
    };
    let moved = |to: &dyn Fn(u32) -> u32| -> Vec<Edit> {
        let notes = steps
            .iter()
            .filter_map(|(step, note)| {
                let mut moved = note.clone();
                place(&mut moved, to(*step));
                (moved != *note).then_some(moved)
            })
            .collect::<Vec<_>>();
        if notes.is_empty() {
            Vec::new()
        } else {
            vec![Edit::ReplaceNotes {
                pattern,
                channel,
                notes,
            }]
        }
    };
    let edits = match transform {
        StepTransform::Shift(by) => {
            let length = i64::from(count);
            moved(&|step| (i64::from(step) + by).rem_euclid(length) as u32)
        }
        StepTransform::Reverse => moved(&|step| count - 1 - step),
        StepTransform::Randomize {
            seed,
            density,
            velocity,
        } => {
            let density = density.clamp(0.0, 1.0);
            let added = (0..count)
                .filter(|&step| unit_random(seed, step) < density)
                .collect::<Vec<_>>();
            let mut edits = Vec::new();
            if !steps.is_empty() {
                edits.push(Edit::RemoveNotes {
                    pattern,
                    channel,
                    ids: steps.iter().map(|(_, note)| note.id).collect(),
                });
            }
            if !added.is_empty() {
                let notes = added
                    .into_iter()
                    .map(|step| Note {
                        id: project.allocate_note_id(),
                        start: step_to_tick(u64::from(step)),
                        length: ticks_per_step(),
                        key,
                        velocity: velocity.clamp(0.0, 1.0),
                        pan: 0.0,
                        muted: false,
                        expr: NoteExpression::default(),
                    })
                    .collect();
                edits.push(Edit::AddNotes {
                    pattern,
                    channel,
                    notes,
                });
            }
            edits
        }
    };
    Ok(edits)
}

/// A value from 0 to 1 that depends only on `seed` and `step`
/// (SplitMix64).
fn unit_random(seed: u64, step: u32) -> f32 {
    let mut z = seed
        .wrapping_add(u64::from(step).wrapping_mul(0x9E37_79B9_7F4A_7C15))
        .wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^= z >> 31;
    (z >> 40) as f32 / (1u64 << 24) as f32
}
