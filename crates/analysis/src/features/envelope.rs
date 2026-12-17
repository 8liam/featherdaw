//! Amplitude envelope: decay time and tail level.

use super::level::to_db;
use super::types::EnvelopeFeatures;
use crate::config::{
    DECAY_DROP_DB, EARLY_FRACTION, ENVELOPE_WINDOW_SECS, EPSILON, SOUND_START_DROP_DB,
    TAIL_FRACTION,
};

/// RMS envelope over 10 ms windows, then decay and tail from it.
///
/// A sound with several hits measures the decay of its loudest one only.
/// The peak time counts from the first window within `SOUND_START_DROP_DB`
/// of the peak, so leading silence does not make a hit look slow.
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
            peak_secs: 0.0,
            early_ratio: 0.0,
        };
    };
    let floor_db = to_db(peak) - DECAY_DROP_DB;
    let end = levels[peak_index..]
        .iter()
        .position(|level| to_db(*level) < floor_db)
        .map_or(levels.len(), |offset| peak_index + offset);
    let start_db = to_db(peak) - SOUND_START_DROP_DB;
    let start = levels
        .iter()
        .position(|level| to_db(*level) >= start_db)
        .unwrap_or(peak_index);
    let sounding = &levels[start..];
    let early_len =
        ((sounding.len() as f32 * EARLY_FRACTION).ceil() as usize).clamp(1, sounding.len());
    let early_mean = sounding[..early_len].iter().sum::<f32>() / early_len as f32;
    let seconds = |windows: usize| windows as f32 * window as f32 / sample_rate as f32;
    let tail_len = ((levels.len() as f32 * TAIL_FRACTION).ceil() as usize).clamp(1, levels.len());
    let tail = &levels[levels.len() - tail_len..];
    let tail_mean = tail.iter().sum::<f32>() / tail.len() as f32;
    EnvelopeFeatures {
        decay_secs: seconds(end - peak_index),
        tail_ratio: (tail_mean / peak).clamp(0.0, 1.0),
        peak_secs: seconds(peak_index.saturating_sub(start)),
        early_ratio: (early_mean / peak).clamp(0.0, 1.0),
    }
}
