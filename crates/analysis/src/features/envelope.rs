//! Amplitude envelope: decay time and tail level.

use super::level::to_db;
use crate::config::{DECAY_DROP_DB, ENVELOPE_WINDOW_SECS, EPSILON, TAIL_FRACTION};

/// Decay and tail of the RMS envelope.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvelopeFeatures {
    /// Seconds from the loudest window until the level falls by `DECAY_DROP_DB`,
    /// or until the end when it never does.
    pub decay_secs: f32,
    /// Mean level over the final `TAIL_FRACTION` against the peak, 0 to 1.
    pub tail_ratio: f32,
}

/// RMS envelope over 10 ms windows, then decay and tail from it.
///
/// A sound with several hits measures the decay of its loudest one only.
pub fn envelope_features(samples: &[f32], sample_rate: u32) -> EnvelopeFeatures {
    let window = ((ENVELOPE_WINDOW_SECS * sample_rate as f32) as usize).max(1);
    let levels: Vec<f32> = samples
        .chunks(window)
        .map(|chunk| {
            (chunk.iter().map(|value| value * value).sum::<f32>() / chunk.len() as f32).sqrt()
        })
        .collect();
    let Some((peak_index, peak)) = levels
        .iter()
        .copied()
        .enumerate()
        .fold(
            None,
            |best: Option<(usize, f32)>, (index, level)| match best {
                Some((_, top)) if top >= level => best,
                _ => Some((index, level)),
            },
        )
        .filter(|(_, peak)| *peak > EPSILON)
    else {
        return EnvelopeFeatures {
            decay_secs: 0.0,
            tail_ratio: 0.0,
        };
    };
    let floor_db = to_db(peak) - DECAY_DROP_DB;
    let end = levels[peak_index..]
        .iter()
        .position(|level| to_db(*level) < floor_db)
        .map_or(levels.len(), |offset| peak_index + offset);
    let tail_len = ((levels.len() as f32 * TAIL_FRACTION).ceil() as usize).clamp(1, levels.len());
    let tail = &levels[levels.len() - tail_len..];
    let tail_mean = tail.iter().sum::<f32>() / tail.len() as f32;
    EnvelopeFeatures {
        decay_secs: (end - peak_index) as f32 * window as f32 / sample_rate as f32,
        tail_ratio: (tail_mean / peak).clamp(0.0, 1.0),
    }
}
