//! Arpeggios.

use studio_core::time::step_to_tick;

use crate::chord::{Chord, check_chords};
use crate::config::{MAX_STEPS, SEMITONES};
use crate::error::ComposeError;
use crate::feel::{Dynamics, default_humanize, dynamics_for};
use crate::groove::humanize;
use crate::note::ComposedNote;
use crate::rng::Rng;
use crate::theory::check_range;

use super::types::{ArpMode, ArpRequest};

/// Every chord tone between the two keys, ascending.
fn tones(chord: Chord, low: u8, high: u8) -> Result<Vec<u8>, ComposeError> {
    let pitches: Vec<u8> = chord.pitches().iter().map(|p| p.value()).collect();
    let keys: Vec<u8> = (low..=high)
        .filter(|key| pitches.contains(&(key % SEMITONES)))
        .collect();
    if keys.is_empty() {
        return Err(ComposeError::RangeTooNarrow { low, high });
    }
    Ok(keys)
}

fn ordered(mut keys: Vec<u8>, mode: ArpMode) -> Vec<u8> {
    match mode {
        ArpMode::Up | ArpMode::Random => {}
        ArpMode::Down => keys.reverse(),
        ArpMode::UpDown => {
            let inner = keys.len().saturating_sub(2);
            let back: Vec<u8> = keys.iter().rev().skip(1).take(inner).copied().collect();
            keys.extend(back);
        }
    }
    keys
}

/// Notes of the arpeggio. The walk restarts on each chord; velocities follow
/// the beat and timing loosens subtly unless humanize is turned off.
pub fn arpeggiate(request: &ArpRequest) -> Result<Vec<ComposedNote>, ComposeError> {
    check_chords(&request.chords, request.steps_per_chord)?;
    check_range(request.low, request.high)?;
    if request.rate_steps == 0 || request.rate_steps > MAX_STEPS {
        return Err(ComposeError::OutOfBounds {
            what: "rate_steps",
            max: u64::from(MAX_STEPS),
        });
    }
    let mut rng = Rng::new(request.seed);
    let dynamics = Dynamics {
        peak: request.velocity.clamp(0.0, 1.0),
        ..dynamics_for(request.genre)
    };
    let mut notes = Vec::new();
    let per_chord = u64::from(request.steps_per_chord);
    for (index, chord) in request.chords.iter().enumerate() {
        let keys = ordered(tones(*chord, request.low, request.high)?, request.mode);
        let start = index as u64 * per_chord;
        let offsets = (0..per_chord).step_by(request.rate_steps as usize);
        for (position, offset) in offsets.enumerate() {
            let slot = match request.mode {
                ArpMode::Random => rng.below(keys.len()),
                _ => position % keys.len(),
            };
            let steps = u64::from(request.rate_steps).min(per_chord - offset);
            notes.push(ComposedNote {
                start: step_to_tick(start + offset),
                length: step_to_tick(steps),
                key: keys[slot],
                velocity: dynamics.velocity(1.0, (start + offset) as u32),
                glide: Default::default(),
            });
        }
    }
    let amount = default_humanize(request.humanize, request.genre, request.seed);
    Ok(humanize(&notes, amount))
}
