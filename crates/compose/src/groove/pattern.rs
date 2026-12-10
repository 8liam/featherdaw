//! Building grooves and turning their lanes into notes.

use studio_core::config::DEFAULT_ROOT_KEY;
use studio_core::time::{Tick, step_to_tick, ticks_per_step};

use crate::config::MAX_STEPS;
use crate::error::ComposeError;
use crate::genre::Genre;
use crate::note::ComposedNote;

use super::config::*;
use super::types::{Groove, LaneSteps};

fn data(genre: Genre) -> &'static GrooveData {
    match genre {
        Genre::Lofi => &LOFI,
        Genre::Trap => &TRAP,
        Genre::House => &HOUSE,
        Genre::Techno => &TECHNO,
        Genre::Drill => &DRILL,
        Genre::Pop => &POP,
        Genre::Cinematic => &CINEMATIC,
        Genre::Ambient => &AMBIENT,
        Genre::Rnb => &RNB,
        Genre::Dnb => &DNB,
    }
}

fn velocity(symbol: char) -> f32 {
    [ACCENT, HIT, GHOST]
        .into_iter()
        .find(|(c, _)| *c == symbol)
        .map_or(0.0, |(_, velocity)| velocity)
}

/// The genre's drum pattern, repeated or cut to `steps`.
pub fn groove(genre: Genre, steps: u32) -> Result<Groove, ComposeError> {
    if steps == 0 || steps > MAX_STEPS {
        return Err(ComposeError::OutOfBounds {
            what: "steps",
            max: u64::from(MAX_STEPS),
        });
    }
    let data = data(genre);
    Ok(Groove {
        genre,
        steps,
        swing: data.swing,
        lanes: data
            .lanes
            .iter()
            .map(|(lane, row)| LaneSteps {
                lane: *lane,
                velocities: row
                    .chars()
                    .cycle()
                    .take(steps as usize)
                    .map(velocity)
                    .collect(),
            })
            .collect(),
    })
}

/// Step-sequencer notes for one lane: one step long at the root key, with
/// `swing` delaying every second step. Lanes past `MAX_STEPS` are cut.
pub fn lane_notes(lane: &LaneSteps, swing: f32) -> Vec<ComposedNote> {
    let step = ticks_per_step();
    let delay = (swing.clamp(0.0, 1.0) * SWING_STEP_SHARE * step.0 as f32).round() as u64;
    lane.velocities
        .iter()
        .take(MAX_STEPS as usize)
        .enumerate()
        .filter(|(_, velocity)| **velocity > 0.0)
        .map(|(index, velocity)| {
            let offset = Tick(if index % 2 == 1 { delay } else { 0 });
            ComposedNote {
                start: step_to_tick(index as u64).saturating_add(offset),
                length: step.saturating_sub(offset),
                key: DEFAULT_ROOT_KEY,
                velocity: velocity.min(1.0),
            }
        })
        .collect()
}
