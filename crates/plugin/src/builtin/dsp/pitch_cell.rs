//! A pitch reading the audio thread writes and an editor reads, without
//! locks: frequency and pitch share one atomic word, so they never tear.

use std::sync::atomic::{AtomicU64, Ordering};

use super::config::CENTS_PER_SEMITONE;
use crate::registry::PitchReading;

/// Bit offset of the frequency in the packed reading.
const FREQUENCY_SHIFT: u32 = 32;
/// The packed reading of no pitch.
const NO_READING: u64 = 0;

/// The latest pitch, or none.
#[derive(Debug, Default)]
pub(in crate::builtin) struct PitchCell(AtomicU64);

impl PitchCell {
    /// Publishes a frequency in Hz and its pitch in MIDI keys.
    pub(in crate::builtin) fn store(&self, frequency: f32, pitch: f32) {
        let word = u64::from(frequency.to_bits()) << FREQUENCY_SHIFT | u64::from(pitch.to_bits());
        self.0.store(word, Ordering::Relaxed);
    }

    /// Publishes that there is no pitch.
    pub(in crate::builtin) fn clear(&self) {
        self.0.store(NO_READING, Ordering::Relaxed);
    }

    pub(in crate::builtin) fn load(&self) -> Option<PitchReading> {
        let word = self.0.load(Ordering::Relaxed);
        if word == NO_READING {
            return None;
        }
        let frequency = f32::from_bits((word >> FREQUENCY_SHIFT) as u32);
        let pitch = f32::from_bits(word as u32);
        let key = pitch.round();
        Some(PitchReading {
            frequency,
            key: key.clamp(0.0, f32::from(u8::MAX)) as u8,
            cents: (pitch - key) * CENTS_PER_SEMITONE as f32,
        })
    }
}
