//! Voice leading: each chord takes the voicing closest to the one before.

use crate::config::SEMITONES;
use crate::error::ComposeError;
use crate::theory::check_range;

use super::config::{REGISTER_BAND, REGISTER_EDGE_WEIGHT, REGISTER_WEIGHT};
use super::types::{Chord, Voicing};
use super::voicing::voice_chord;

/// Total semitones the voices move from `from` to `to`. Voicings of the same
/// size pair up low to high; otherwise each new key counts its distance to the
/// nearest old key.
pub fn voice_movement(from: &[u8], to: &[u8]) -> u32 {
    if from.len() == to.len() {
        let mut a = from.to_vec();
        let mut b = to.to_vec();
        a.sort_unstable();
        b.sort_unstable();
        return a
            .iter()
            .zip(&b)
            .map(|(x, y)| u32::from(x.abs_diff(*y)))
            .sum();
    }
    to.iter()
        .map(|key| {
            from.iter()
                .map(|old| u32::from(old.abs_diff(*key)))
                .min()
                .unwrap_or(0)
        })
        .sum()
}

/// Every voicing of the chord in the range, in each inversion and octave.
fn candidates(chord: Chord, voicing: Voicing) -> Vec<Vec<u8>> {
    let tones = chord.intervals().len() as u8;
    let mut found: Vec<Vec<u8>> = Vec::new();
    for inversion in 0..tones {
        for low in voicing.low..=voicing.high {
            let attempt = Voicing {
                inversion,
                low,
                ..voicing
            };
            if let Ok(keys) = voice_chord(chord, attempt)
                && !found.contains(&keys)
            {
                found.push(keys);
            }
        }
    }
    found
}

fn register_cost(keys: &[u8], center: u8) -> f32 {
    let sum: u32 = keys.iter().map(|key| u32::from(*key)).sum();
    let mean = sum as f32 / keys.len().max(1) as f32;
    let distance = (mean - f32::from(center)).abs();
    distance * REGISTER_WEIGHT + (distance - REGISTER_BAND).max(0.0) * REGISTER_EDGE_WEIGHT
}

/// One voicing per chord, inside `voicing.low..=voicing.high`. The first
/// chord keeps the requested inversion and sits nearest `center`; each later
/// chord takes the voicing with the least movement from the one before, which
/// holds common tones, plus a pull toward `center` so the part stays in a
/// comfortable register.
pub fn voice_lead(
    chords: &[Chord],
    voicing: Voicing,
    center: u8,
) -> Result<Vec<Vec<u8>>, ComposeError> {
    check_range(voicing.low, voicing.high)?;
    let mut voiced: Vec<Vec<u8>> = Vec::with_capacity(chords.len());
    for chord in chords {
        let options = candidates(*chord, voicing);
        let best = match voiced.last() {
            None => {
                let wanted = voice_chord(*chord, voicing)?;
                let bass_class = wanted.first().map(|key| key % SEMITONES);
                options
                    .iter()
                    .filter(|keys| keys.first().map(|key| key % SEMITONES) == bass_class)
                    .min_by(|a, b| register_cost(a, center).total_cmp(&register_cost(b, center)))
                    .cloned()
                    .unwrap_or(wanted)
            }
            Some(previous) => {
                let cost = |keys: &Vec<u8>| {
                    voice_movement(previous, keys) as f32 + register_cost(keys, center)
                };
                options
                    .iter()
                    .min_by(|a, b| cost(a).total_cmp(&cost(b)))
                    .cloned()
                    .ok_or(ComposeError::RangeTooNarrow {
                        low: voicing.low,
                        high: voicing.high,
                    })?
            }
        };
        voiced.push(best);
    }
    Ok(voiced)
}
