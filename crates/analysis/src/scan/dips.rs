//! How far a master chain pulls the mix down on hits.

use super::config::{DIP_FRAME_SECS, DIP_PERCENTILE, SOUNDING_DROP_DB};
use crate::features::to_db;

/// Gain a chain applied over time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GainDips {
    /// Gain it applies most of the time, in dB.
    pub usual_db: f32,
    /// How far under the usual gain it goes in its deepest twentieth, in
    /// dB, 0 or more.
    pub dip_db: f32,
}

/// Compares `before` and `after` a chain, both mono and in time. `None`
/// when `before` is silent.
pub fn gain_dips(before: &[f32], after: &[f32], sample_rate: u32) -> Option<GainDips> {
    let window = ((DIP_FRAME_SECS * sample_rate as f32) as usize).max(1);
    let levels = |samples: &[f32]| -> Vec<f32> {
        samples
            .chunks(window)
            .map(|chunk| {
                to_db((chunk.iter().map(|v| v * v).sum::<f32>() / chunk.len() as f32).sqrt())
            })
            .collect()
    };
    let (before, after) = (levels(before), levels(after));
    let loudest = before.iter().copied().fold(f32::MIN, f32::max);
    if before.is_empty() || loudest <= crate::config::DB_FLOOR {
        return None;
    }
    let mut gains: Vec<f32> = before
        .iter()
        .zip(&after)
        .filter(|(before, _)| **before > loudest - SOUNDING_DROP_DB / 2.0)
        .map(|(before, after)| after - before)
        .collect();
    gains.sort_by(f32::total_cmp);
    let at = |share: f32| {
        gains
            .get(((gains.len() - 1) as f32 * share) as usize)
            .copied()
    };
    let usual = at(0.5)?;
    Some(GainDips {
        usual_db: usual,
        dip_db: (usual - at(DIP_PERCENTILE)?).max(0.0),
    })
}
