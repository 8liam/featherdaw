//! Basslines from chord roots.

use studio_core::time::{TimeSignature, step_to_tick, ticks_per_bar, ticks_per_step};

use crate::chord::check_chords;
use crate::config::SEMITONES;
use crate::error::ComposeError;
use crate::note::ComposedNote;
use crate::theory::transpose;

use super::config::*;
use super::types::{BassRequest, BassRhythm};

fn hits(rhythm: BassRhythm) -> &'static [BassHit] {
    match rhythm {
        BassRhythm::Sustain => SUSTAIN,
        BassRhythm::Eighths => EIGHTHS,
        BassRhythm::Offbeat => OFFBEAT,
        BassRhythm::Octaves => OCTAVES,
        BassRhythm::Syncopated => SYNCOPATED,
        BassRhythm::Sub808 => SUB808,
    }
}

/// Notes of the bassline. Hits are cut at each chord change.
pub fn bassline(request: &BassRequest) -> Result<Vec<ComposedNote>, ComposeError> {
    check_chords(&request.chords, request.steps_per_chord)?;
    let per_chord = request.steps_per_chord;
    let bar_ticks = ticks_per_bar(TimeSignature::default());
    let bar_steps = (bar_ticks.0 / ticks_per_step().0) as usize;
    let mut notes = Vec::new();
    for (index, chord) in request.chords.iter().enumerate() {
        let above = (chord.root.value() + SEMITONES - request.low % SEMITONES) % SEMITONES;
        let root = transpose(request.low, i32::from(above))?;
        let chord_start = index as u64 * u64::from(per_chord);
        for bar in (0..per_chord).step_by(bar_steps) {
            for (step, length, interval, share) in hits(request.rhythm) {
                let offset = bar + step;
                if offset >= per_chord {
                    continue;
                }
                notes.push(ComposedNote {
                    start: step_to_tick(chord_start + u64::from(offset)),
                    length: step_to_tick(u64::from((*length).min(per_chord - offset))),
                    key: transpose(root, i32::from(*interval))?,
                    velocity: (request.velocity * share).clamp(0.0, 1.0),
                });
            }
        }
    }
    Ok(notes)
}
