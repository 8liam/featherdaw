//! Seeded motifs: call and response phrases that stay in a scale.

use studio_core::time::step_to_tick;

use crate::config::{MAX_STEPS, SEMITONES};
use crate::error::ComposeError;
use crate::feel::{Dynamics, default_humanize, dynamics_for};
use crate::groove::humanize;
use crate::note::ComposedNote;
use crate::rng::Rng;
use crate::theory::check_range;

use super::config::*;
use super::types::MotifRequest;

/// One rhythm slot of a phrase half: onset, length, rest.
type Slot = (u32, u32, bool);

/// Pitch classes that count as chord tones at `step`: the sounding chord's,
/// or the tonic triad without chords.
fn chord_classes(request: &MotifRequest, step: u32) -> Vec<u8> {
    let chords = request.chords.as_deref().unwrap_or_default();
    let per_chord = request.steps_per_chord.max(1);
    match chords.get((step / per_chord) as usize % chords.len().max(1)) {
        Some(chord) => chord.pitches().iter().map(|p| p.value()).collect(),
        None => {
            let degrees = request.key.scale.degrees();
            TRIAD_STEPS
                .iter()
                .filter_map(|step| degrees.get(*step))
                .map(|degree| request.key.root.transposed(i32::from(*degree)).value())
                .collect()
        }
    }
}

/// A key index whose pitch class is in `classes`: the nearest one below or
/// above `index`, whichever sits closer to `previous`. `index` when none fits.
fn snap(keys: &[u8], index: usize, classes: &[u8], previous: Option<usize>) -> usize {
    let fits = |i: &usize| {
        keys.get(*i)
            .is_some_and(|key| classes.contains(&(key % SEMITONES)))
    };
    let below = (0..=index).rev().find(fits);
    let above = (index..keys.len()).find(fits);
    let anchor = previous.unwrap_or(index);
    match (below, above) {
        (Some(low), Some(high)) => {
            let key = |i: usize| (anchor.abs_diff(i), index.abs_diff(i));
            if key(high) < key(low) { high } else { low }
        }
        (Some(found), None) | (None, Some(found)) => found,
        (None, None) => index,
    }
}

/// A rhythm for one call or response: seeded lengths, a few inner rests and a
/// closing rest so phrases breathe.
fn rhythm(rng: &mut Rng, half: u32) -> Vec<Slot> {
    let body = if half >= PHRASE_REST_MIN_HALF {
        half - PHRASE_REST_STEPS
    } else {
        half
    };
    let mut slots = Vec::new();
    let mut step = 0;
    while step < body {
        let length = rng
            .pick(MOTIF_LENGTHS)
            .copied()
            .unwrap_or(1)
            .min(body - step);
        let rest = step > 0 && rng.unit() < MOTIF_REST_CHANCE;
        slots.push((step, length, rest));
        step += length;
    }
    slots
}

/// Scale indexes for `slots` played from `half_start`, starting on `start`:
/// mostly steps, every leap followed by a step back the other way, and strong
/// beats moved to the nearest chord tone.
fn line(
    rng: &mut Rng,
    request: &MotifRequest,
    keys: &[u8],
    slots: &[Slot],
    half_start: u32,
    start: usize,
) -> Vec<usize> {
    let mut index = start;
    let mut last_move: i64 = 0;
    let mut out: Vec<usize> = Vec::with_capacity(slots.len());
    for (position, (onset, ..)) in slots.iter().enumerate() {
        let previous = out.last().copied();
        if position > 0 {
            let change = if last_move.abs() >= LEAP_DEGREES {
                -last_move.signum()
            } else {
                rng.pick(MOTIF_MOVES).copied().unwrap_or(0)
            };
            index = reflect(index as i64 + change, keys.len());
        }
        let at = half_start + onset;
        if at.is_multiple_of(STRONG_STEPS) {
            index = snap(keys, index, &chord_classes(request, at), previous);
        }
        last_move = previous.map_or(0, |p| index as i64 - p as i64);
        out.push(index);
    }
    out
}

/// A melody built from phrases of up to two bars. Each phrase is a call and a
/// response on the same rhythm: the response repeats the start of the call,
/// then varies it and lands on a chord tone. Later phrases repeat the first
/// with new endings. Strong beats take chord tones, motion is mostly stepwise
/// with leaps resolved, each half ends in a rest, and the last note lands on
/// the tonic (on a tone of the last chord when chords are given).
pub fn motif(request: &MotifRequest) -> Result<Vec<ComposedNote>, ComposeError> {
    let MotifRequest {
        key,
        seed,
        steps,
        low,
        high,
        velocity,
        ..
    } = *request;
    check_range(low, high)?;
    if steps == 0 || steps > MAX_STEPS {
        return Err(ComposeError::OutOfBounds {
            what: "steps",
            max: u64::from(MAX_STEPS),
        });
    }
    if request.chords.as_ref().is_some_and(Vec::is_empty) {
        return Err(ComposeError::EmptyProgression);
    }
    let keys = key.keys_in(low, high);
    if keys.is_empty() {
        return Err(ComposeError::RangeTooNarrow { low, high });
    }
    let mut rng = Rng::new(seed);
    let phrase = steps.min(PHRASE_STEPS);
    let half = (phrase / 2).max(1);
    let slots = rhythm(&mut rng, half);
    let start = snap(&keys, keys.len() / 2, &chord_classes(request, 0), None);
    let call = line(&mut rng, request, &keys, &slots, 0, start);
    let keep = ((call.len() as f32 * RESPONSE_REPEAT_SHARE) as usize).clamp(1, call.len().max(1));
    let vary = |rng: &mut Rng| -> Vec<usize> {
        let from = call.get(keep - 1).copied().unwrap_or(start);
        let tail = line(
            rng,
            request,
            &keys,
            slots.get(keep - 1..).unwrap_or_default(),
            half,
            from,
        );
        call.iter().take(keep - 1).copied().chain(tail).collect()
    };
    let responses = [vary(&mut rng), vary(&mut rng)];
    let count = slots.len();
    let mut placed: Vec<(u32, u32, usize)> = Vec::new();
    for (number, phrase_start) in (0..steps).step_by(phrase as usize).enumerate() {
        for (part, half_start) in [(0, phrase_start), (1, phrase_start + half)] {
            if half_start >= steps {
                break;
            }
            let pitches = match part {
                0 => &call,
                _ => &responses[number % responses.len()],
            };
            for (position, ((onset, length, rest), index)) in slots.iter().zip(pitches).enumerate()
            {
                let at = half_start + onset;
                if *rest || at >= steps {
                    continue;
                }
                let closes = part == 1 && position + 1 == count;
                let index = if at % STRONG_STEPS == 0 || closes {
                    let previous = placed.last().map(|(.., index)| *index);
                    snap(&keys, *index, &chord_classes(request, at), previous)
                } else {
                    *index
                };
                placed.push((at, (*length).min(steps - at), index));
            }
        }
    }
    if let Some(last) = placed.last_mut() {
        let classes = match request.chords {
            Some(_) => {
                let chord = chord_classes(request, last.0);
                let tonic = key.root.value();
                if chord.contains(&tonic) {
                    vec![tonic]
                } else {
                    chord
                }
            }
            None => vec![key.root.value()],
        };
        last.2 = snap(&keys, last.2, &classes, None);
    }
    let dynamics = Dynamics {
        peak: velocity.clamp(0.0, 1.0),
        ..dynamics_for(request.genre)
    };
    let notes: Vec<ComposedNote> = placed
        .into_iter()
        .filter_map(|(at, length, index)| {
            Some(ComposedNote {
                start: step_to_tick(u64::from(at)),
                length: step_to_tick(u64::from(length)),
                key: *keys.get(index)?,
                velocity: dynamics.velocity(1.0, at),
                glide: Default::default(),
            })
        })
        .collect();
    let amount = default_humanize(request.humanize, request.genre, seed);
    Ok(humanize(&notes, amount))
}

/// Bounces an index back inside `0..len`. `len` must not be zero.
fn reflect(index: i64, len: usize) -> usize {
    let top = len as i64 - 1;
    let bounced = if index < 0 {
        -index
    } else if index > top {
        2 * top - index
    } else {
        index
    };
    bounced.clamp(0, top) as usize
}
