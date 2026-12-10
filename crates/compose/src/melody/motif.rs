//! Seeded motifs that stay in a scale.

use studio_core::time::step_to_tick;

use crate::config::MAX_STEPS;
use crate::error::ComposeError;
use crate::note::ComposedNote;
use crate::rng::Rng;
use crate::theory::{PitchClass, check_range};

use super::config::*;
use super::types::MotifRequest;

/// A random walk over the scale that starts and ends on the tonic when the
/// range holds it.
pub fn motif(request: &MotifRequest) -> Result<Vec<ComposedNote>, ComposeError> {
    let MotifRequest {
        key,
        seed,
        steps,
        low,
        high,
        velocity,
    } = *request;
    check_range(low, high)?;
    if steps == 0 || steps > MAX_STEPS {
        return Err(ComposeError::OutOfBounds {
            what: "steps",
            max: u64::from(MAX_STEPS),
        });
    }
    let keys = key.keys_in(low, high);
    if keys.is_empty() {
        return Err(ComposeError::RangeTooNarrow { low, high });
    }
    let tonics: Vec<usize> = (0..keys.len())
        .filter(|i| PitchClass::of_key(keys[*i]) == key.root)
        .collect();
    let mut index = tonics.first().copied().unwrap_or(0);
    let mut rng = Rng::new(seed);
    let mut notes = Vec::new();
    let mut step = 0;
    while step < steps {
        let length = rng
            .pick(MOTIF_LENGTHS)
            .copied()
            .unwrap_or(1)
            .min(steps - step);
        let first = step == 0;
        let last = step + length == steps;
        if !first {
            let change = rng.pick(MOTIF_MOVES).copied().unwrap_or(0);
            index = reflect(index as i64 + change, keys.len());
        }
        if last {
            let nearest = tonics.iter().min_by_key(|t| t.abs_diff(index));
            index = nearest.copied().unwrap_or(index);
        }
        if first || last || rng.unit() >= MOTIF_REST_CHANCE {
            notes.push(ComposedNote {
                start: step_to_tick(u64::from(step)),
                length: step_to_tick(u64::from(length)),
                key: keys[index],
                velocity: velocity.clamp(0.0, 1.0),
            });
        }
        step += length;
    }
    Ok(notes)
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
