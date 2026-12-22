//! Levels of parts of a sound.

use std::ops::Range;

use super::config::{ATTACK_RISE, ATTACK_WINDOW_SECS, VELOCITY_MIN};
use crate::error::AnalysisError;

/// Refuses audio nothing can be heard in.
pub(super) fn check(samples: &[f32], sample_rate: u32) -> Result<(), AnalysisError> {
    if sample_rate == 0 {
        return Err(AnalysisError::InvalidSampleRate);
    }
    if samples.is_empty() {
        return Err(AnalysisError::Empty);
    }
    Ok(())
}

/// RMS of `range`, cut off at the ends of `samples`.
pub(super) fn rms(samples: &[f32], range: Range<usize>) -> f32 {
    let end = range.end.min(samples.len());
    let part = &samples[range.start.min(end)..end];
    (part.iter().map(|v| v * v).sum::<f32>() / part.len().max(1) as f32).sqrt()
}

/// The velocity of a sound at `level` when the loudest is at `loudest`.
pub(super) fn velocity(level: f32, loudest: f32) -> f32 {
    (level / loudest.max(f32::MIN_POSITIVE))
        .sqrt()
        .clamp(VELOCITY_MIN, 1.0)
}

/// Whether the level rises at `at`. A change of pitch alone does not.
pub(super) fn rises(samples: &[f32], sample_rate: u32, at: usize) -> bool {
    let window = (ATTACK_WINDOW_SECS * f64::from(sample_rate)) as usize;
    let before = rms(samples, at.saturating_sub(window)..at);
    rms(samples, at..at + window) > before * ATTACK_RISE
}
