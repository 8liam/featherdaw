//! Placing chord tones inside a key range.

use crate::config::SEMITONES;
use crate::error::ComposeError;
use crate::theory::{PitchClass, check_range};

use super::types::{Chord, Voicing, VoicingStyle};

/// Semitones from `from` up to the pitch class `to`.
fn distance_up(from: u32, to: u32) -> u32 {
    let octave = u32::from(SEMITONES);
    (to % octave + octave - from % octave) % octave
}

/// MIDI keys of the chord, ascending, with the bass as low as the range allows.
pub fn voice_chord(chord: Chord, voicing: Voicing) -> Result<Vec<u8>, ComposeError> {
    let Voicing {
        style,
        inversion,
        low,
        high,
    } = voicing;
    check_range(low, high)?;
    let octave = u32::from(SEMITONES);
    let mut offsets: Vec<u32> = chord.intervals().iter().map(|i| u32::from(*i)).collect();
    for _ in 0..usize::from(inversion) % offsets.len() {
        if let Some(bass) = offsets.first_mut() {
            *bass += octave;
        }
        offsets.sort_unstable();
    }
    if style == VoicingStyle::Spread {
        for offset in offsets.iter_mut().skip(1).step_by(2) {
            *offset += octave;
        }
        offsets.sort_unstable();
    }
    let bass_offset = offsets.first().copied().unwrap_or(0);
    let bass_pitch = chord.root.value();
    let bass_class = PitchClass::new(bass_pitch + (bass_offset % octave) as u8);
    let bass = u32::from(low) + distance_up(u32::from(low), u32::from(bass_class.value()));
    offsets
        .into_iter()
        .map(|offset| {
            u8::try_from(bass + offset - bass_offset)
                .ok()
                .filter(|key| *key <= high)
                .ok_or(ComposeError::RangeTooNarrow { low, high })
        })
        .collect()
}
