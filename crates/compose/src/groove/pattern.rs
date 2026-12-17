//! Building grooves and turning their lanes into notes.

use studio_core::config::DEFAULT_ROOT_KEY;
use studio_core::time::{Tick, step_to_tick, ticks_per_step};

use crate::config::MAX_STEPS;
use crate::error::ComposeError;
use crate::feel::{Dynamics, STEPS_PER_BAR, default_humanize, genre_feel};
use crate::genre::Genre;
use crate::note::ComposedNote;
use crate::rng::Rng;

use super::config::*;
use super::humanize::humanize;
use super::types::{DrumLane, GridLane, Groove, GrooveRequest, Humanize, LaneSteps};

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
        Genre::Jerk => &JERK,
        Genre::Plugg => &PLUGG,
        Genre::Pluggnb => &PLUGGNB,
        Genre::Rage => &RAGE,
        Genre::JerseyClub => &JERSEY_CLUB,
        Genre::UkJerk => &UK_JERK,
    }
}

/// Written strength of a step symbol, 0 for a rest.
fn share(symbol: char) -> f32 {
    [ACCENT, HIT, GHOST]
        .into_iter()
        .find(|(c, _)| *c == symbol)
        .map_or(0.0, |(_, share)| share)
}

/// Velocities of a row repeated over `steps`, shaped by metric accents.
fn row_velocities(row: &str, steps: u32, dynamics: Dynamics) -> Vec<f32> {
    row.chars()
        .cycle()
        .take(steps as usize)
        .zip(0..)
        .map(|(symbol, step)| velocity(share(symbol), step, dynamics))
        .collect()
}

fn velocity(share: f32, step: u32, dynamics: Dynamics) -> f32 {
    if share > 0.0 {
        dynamics.velocity(share, step)
    } else {
        0.0
    }
}

/// The genre's default drum pattern, repeated or cut to `steps`.
pub fn groove(genre: Genre, steps: u32) -> Result<Groove, ComposeError> {
    build_groove(&GrooveRequest::new(genre, steps))
}

fn check_grid(grid: &[GridLane]) -> Result<(), ComposeError> {
    for lane in grid {
        if lane.steps.is_empty() || lane.steps.len() > MAX_GRID_STEPS {
            return Err(ComposeError::OutOfBounds {
                what: "grid steps",
                max: MAX_GRID_STEPS as u64,
            });
        }
        if lane
            .steps
            .iter()
            .any(|p| !p.is_finite() || !(0.0..=1.0).contains(p))
        {
            return Err(ComposeError::InvalidValue {
                what: "grid step probability",
                expected: "a number from 0 to 1",
            });
        }
    }
    Ok(())
}

/// Velocities drawn from a probability grid: 1 always plays, 0 never does.
fn grid_velocities(lane: &GridLane, steps: u32, rng: &mut Rng, dynamics: Dynamics) -> Vec<f32> {
    (0..steps)
        .map(|step| {
            let chance = lane
                .steps
                .get(step as usize % lane.steps.len())
                .copied()
                .unwrap_or(0.0);
            let plays = chance >= 1.0 || (chance > 0.0 && rng.unit() < chance);
            let strength = GHOST.1 + (GRID_FULL_SHARE - GHOST.1) * chance;
            velocity(if plays { strength } else { 0.0 }, step, dynamics)
        })
        .collect()
}

/// Writes `row` over the last steps of `bar` in `lane`, if the lane plays.
fn write_fill(lanes: &mut [LaneSteps], rows: &[Row], bar: u32, dynamics: Dynamics) {
    for (voice, row) in rows {
        let Some(lane) = lanes.iter_mut().find(|lane| lane.lane == *voice) else {
            continue;
        };
        let len = row.chars().count() as u32;
        let first = (bar + 1) * STEPS_PER_BAR - len.min(STEPS_PER_BAR);
        for (offset, symbol) in row.chars().enumerate() {
            let step = first + offset as u32;
            if let Some(slot) = lane.velocities.get_mut(step as usize) {
                *slot = velocity(share(symbol), step, dynamics);
            }
        }
    }
}

/// Splits closed hat steps of `bar` into rolls.
fn write_roll(lanes: &mut [LaneSteps], roll: &[Roll], bar: u32, dynamics: Dynamics) {
    let Some(hat) = lanes
        .iter_mut()
        .find(|lane| lane.lane == DrumLane::ClosedHat)
    else {
        return;
    };
    hat.ratchets.resize(hat.velocities.len(), 1);
    for (step, hits) in roll {
        let step = bar * STEPS_PER_BAR + step;
        let index = step as usize;
        if let (Some(slot), Some(ratchet)) =
            (hat.velocities.get_mut(index), hat.ratchets.get_mut(index))
        {
            if *slot <= 0.0 {
                *slot = velocity(HIT.1, step, dynamics);
            }
            *ratchet = (*hits).min(MAX_RATCHET);
        }
    }
}

/// Silences closed hats where an open hat plays, as a hi-hat choke does.
/// Runs before grid lanes go in, so a reference grid is kept as given.
fn choke(lanes: &mut [LaneSteps]) {
    let open: Vec<f32> = match lanes.iter().find(|lane| lane.lane == DrumLane::OpenHat) {
        Some(lane) => lane.velocities.clone(),
        None => return,
    };
    if let Some(hat) = lanes
        .iter_mut()
        .find(|lane| lane.lane == DrumLane::ClosedHat)
    {
        for (closed, open) in hat.velocities.iter_mut().zip(open) {
            if open > 0.0 {
                *closed = 0.0;
            }
        }
    }
}

/// A drum groove: a genre variant (or reference grid lanes), with ghost
/// notes, chokes, hat rolls, fills every 4th and 8th bar and optional crashes.
pub fn build_groove(request: &GrooveRequest) -> Result<Groove, ComposeError> {
    let steps = request.steps;
    if steps == 0 || steps > MAX_STEPS {
        return Err(ComposeError::OutOfBounds {
            what: "steps",
            max: u64::from(MAX_STEPS),
        });
    }
    check_grid(&request.grid)?;
    let swing = match request.swing {
        Some(swing) if !swing.is_finite() || !(0.0..=1.0).contains(&swing) => {
            return Err(ComposeError::InvalidValue {
                what: "swing",
                expected: "a number from 0 to 1",
            });
        }
        Some(swing) => swing,
        None => data(request.genre).swing,
    };
    let data = data(request.genre);
    let dynamics = genre_feel(request.genre).dynamics;
    let count = data.variants.len().max(1) as u64;
    let variant = request.variant.map_or(request.seed, u64::from) % count;
    let rows = data.variants.get(variant as usize).copied().unwrap_or(&[]);
    let mut rng = Rng::new(request.seed);
    let mut lanes: Vec<LaneSteps> = rows
        .iter()
        .map(|(lane, row)| LaneSteps {
            lane: *lane,
            velocities: row_velocities(row, steps, dynamics),
            ratchets: Vec::new(),
        })
        .collect();
    choke(&mut lanes);
    for grid in &request.grid {
        let velocities = grid_velocities(grid, steps, &mut rng, dynamics);
        match lanes.iter_mut().find(|lane| lane.lane == grid.lane) {
            Some(lane) => lane.velocities = velocities,
            None => lanes.push(LaneSteps {
                lane: grid.lane,
                velocities,
                ratchets: Vec::new(),
            }),
        }
    }
    let bars = steps / STEPS_PER_BAR;
    let grid_hat = request.grid.iter().any(|g| g.lane == DrumLane::ClosedHat);
    if !data.rolls.is_empty() && !grid_hat {
        for bar in (0..bars).filter(|bar| (bar + 1) % ROLL_EVERY == 0) {
            if let Some(roll) = rng.pick(data.rolls) {
                write_roll(&mut lanes, roll, bar, dynamics);
            }
        }
    }
    let mut fill_bars = Vec::new();
    if request.fills.unwrap_or(true) && bars >= FILL_MIN_BARS {
        for bar in 0..bars {
            let rows = if (bar + 1) % LONG_FILL_EVERY == 0 {
                data.long_fill
            } else if (bar + 1) % SHORT_FILL_EVERY == 0 {
                data.short_fill
            } else {
                continue;
            };
            write_fill(&mut lanes, rows, bar, dynamics);
            fill_bars.push(bar);
        }
    }
    if request.crash {
        let velocities = (0..steps)
            .map(|step| {
                let bar = step / STEPS_PER_BAR;
                let opens = step % STEPS_PER_BAR == 0
                    && (bar == 0
                        || (bar.is_multiple_of(LONG_FILL_EVERY) && fill_bars.contains(&(bar - 1))));
                velocity(if opens { ACCENT.1 } else { 0.0 }, step, dynamics)
            })
            .collect();
        lanes.push(LaneSteps {
            lane: DrumLane::Crash,
            velocities,
            ratchets: Vec::new(),
        });
    }
    Ok(Groove {
        genre: request.genre,
        steps,
        swing,
        lanes,
        variant: variant as u32,
        fill_bars,
    })
}

/// Step-sequencer notes for one lane: one step long at the root key, with
/// `swing` delaying every second step. A ratcheted step splits into evenly
/// spaced hits that fade slightly. Lanes past `MAX_STEPS` are cut.
pub fn lane_notes(lane: &LaneSteps, swing: f32) -> Vec<ComposedNote> {
    let step = ticks_per_step();
    let delay = (swing.clamp(0.0, 1.0) * SWING_STEP_SHARE * step.0 as f32).round() as u64;
    let mut notes = Vec::new();
    for (index, velocity) in lane
        .velocities
        .iter()
        .take(MAX_STEPS as usize)
        .enumerate()
        .filter(|(_, velocity)| **velocity > 0.0)
    {
        let offset = if index % 2 == 1 { delay } else { 0 };
        let start = step_to_tick(index as u64).0 + offset;
        let span = step.0.saturating_sub(offset);
        let hits = u64::from(
            lane.ratchets
                .get(index)
                .copied()
                .unwrap_or(1)
                .clamp(1, MAX_RATCHET),
        );
        let each = (span / hits).max(1);
        for hit in 0..hits {
            let fade = 1.0 - hit as f32 / (hits as f32 * f32::from(MAX_RATCHET));
            notes.push(ComposedNote {
                start: Tick(start + hit * each),
                length: Tick(if hit + 1 == hits {
                    span - hit * each
                } else {
                    each
                }),
                key: DEFAULT_ROOT_KEY,
                velocity: (velocity * fade).min(1.0),
                glide: Default::default(),
            });
        }
    }
    notes
}

/// Notes of every lane of the groove, loosened by `given` or by the genre's
/// subtle humanize seeded with `seed`. Each lane gets its own offsets.
pub fn groove_notes(
    groove: &Groove,
    given: Option<Humanize>,
    seed: u64,
) -> Vec<(DrumLane, Vec<ComposedNote>)> {
    let amount = default_humanize(given, Some(groove.genre), seed);
    groove
        .lanes
        .iter()
        .zip(0u64..)
        .map(|(lane, index)| {
            let notes = humanize(&lane_notes(lane, groove.swing), amount.salted(index));
            (lane.lane, notes)
        })
        .collect()
}
