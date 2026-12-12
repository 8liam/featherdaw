//! Chord tones, names and block-chord notes.

use studio_core::time::step_to_tick;

use crate::config::{MAX_CHORDS, MAX_STEPS};
use crate::error::ComposeError;
use crate::note::ComposedNote;
use crate::theory::PitchClass;

use super::config::quality_spec;
use super::types::{Chord, ChordQuality, Voicing};
use super::voicing::voice_chord;

impl Chord {
    /// A root and a quality.
    pub fn new(root: PitchClass, quality: ChordQuality) -> Self {
        Self { root, quality }
    }

    /// Semitones above the root.
    pub fn intervals(self) -> &'static [u8] {
        quality_spec(self.quality).0
    }

    /// The chord tones as pitch classes, root first.
    pub fn pitches(self) -> Vec<PitchClass> {
        self.intervals()
            .iter()
            .map(|step| self.root.transposed(i32::from(*step)))
            .collect()
    }

    /// The chord symbol, such as `Dm` or `G7`.
    pub fn name(self) -> String {
        format!("{}{}", self.root.name(), quality_spec(self.quality).1)
    }
}

/// Checks the chord count and the length of each chord.
pub(crate) fn check_chords(chords: &[Chord], steps_per_chord: u32) -> Result<(), ComposeError> {
    if chords.is_empty() {
        return Err(ComposeError::EmptyProgression);
    }
    if chords.len() > MAX_CHORDS {
        return Err(ComposeError::OutOfBounds {
            what: "chords",
            max: MAX_CHORDS as u64,
        });
    }
    if steps_per_chord == 0 || steps_per_chord > MAX_STEPS {
        return Err(ComposeError::OutOfBounds {
            what: "steps_per_chord",
            max: u64::from(MAX_STEPS),
        });
    }
    Ok(())
}

/// Held block chords, one every `steps_per_chord` steps.
pub fn chord_notes(
    chords: &[Chord],
    voicing: Voicing,
    steps_per_chord: u32,
    velocity: f32,
) -> Result<Vec<ComposedNote>, ComposeError> {
    check_chords(chords, steps_per_chord)?;
    let length = step_to_tick(u64::from(steps_per_chord));
    let mut notes = Vec::new();
    for (index, chord) in chords.iter().enumerate() {
        let start = step_to_tick(index as u64 * u64::from(steps_per_chord));
        notes.extend(
            voice_chord(*chord, voicing)?
                .into_iter()
                .map(|key| ComposedNote {
                    start,
                    length,
                    key,
                    velocity: velocity.clamp(0.0, 1.0),
                    glide: Default::default(),
                }),
        );
    }
    Ok(notes)
}
