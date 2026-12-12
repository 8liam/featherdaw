//! Small numeric helpers shared by the song stages.

use std::ops::Range;

use crate::config::EPSILON;

/// Arithmetic mean, zero for an empty slice.
pub(super) fn mean(values: &[f32]) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f32>() / values.len() as f32
}

/// Value at quantile `q` (0 to 1) by nearest rank, zero for an empty slice.
pub(super) fn quantile(values: &[f32], q: f32) -> f32 {
    let mut sorted: Vec<f32> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if sorted.is_empty() {
        return 0.0;
    }
    sorted.sort_by(f32::total_cmp);
    let rank = (q.clamp(0.0, 1.0) * (sorted.len() - 1) as f32).round() as usize;
    sorted.get(rank).copied().unwrap_or(0.0)
}

/// Cosine similarity, zero when either side is silent.
pub(super) fn cosine(a: &[f32], b: &[f32]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let norm = (a.iter().map(|x| x * x).sum::<f32>() * b.iter().map(|y| y * y).sum::<f32>()).sqrt();
    if norm <= EPSILON { 0.0 } else { dot / norm }
}

/// Euclidean distance over the shorter length.
pub(super) fn distance(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b)
        .map(|(x, y)| (x - y).powi(2))
        .sum::<f32>()
        .sqrt()
}

/// Clamps to 0..=1, mapping NaN to zero.
pub(super) fn unit(value: f32) -> f32 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// Frames whose centres (`index * hop`) lie in `start..end` seconds.
pub(super) fn frame_range(len: usize, hop_secs: f32, start: f64, end: f64) -> Range<usize> {
    let hop = f64::from(hop_secs).max(f64::from(EPSILON));
    let first = (start / hop).ceil().max(0.0) as usize;
    let last = (end / hop).ceil().max(0.0) as usize;
    first.min(len)..last.min(len)
}

/// Largest value with its frame among frames centred in `start..=end`.
pub(super) fn window_peak(
    values: &[f32],
    hop_secs: f32,
    start: f64,
    end: f64,
) -> Option<(usize, f32)> {
    let range = frame_range(
        values.len(),
        hop_secs,
        start,
        end + f64::from(hop_secs) * 0.5,
    );
    let offset = range.start;
    values
        .get(range)?
        .iter()
        .copied()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(index, value)| (index + offset, value))
}

/// Sub-frame offset of a peak at `index`, from a parabola through it and its
/// neighbours, in -0.5..=0.5 frames.
pub(super) fn parabolic_offset(values: &[f32], index: usize) -> f32 {
    let (Some(left), Some(centre), Some(right)) = (
        index.checked_sub(1).and_then(|i| values.get(i)),
        values.get(index),
        values.get(index + 1),
    ) else {
        return 0.0;
    };
    let curvature = left - 2.0 * centre + right;
    if curvature >= 0.0 {
        return 0.0;
    }
    (0.5 * (left - right) / curvature).clamp(-0.5, 0.5)
}

/// Unit-length copy, or zeros for silence.
pub(super) fn normalized<const N: usize>(values: &[f32; N]) -> [f32; N] {
    let norm = values.iter().map(|v| v * v).sum::<f32>().sqrt();
    if norm <= EPSILON {
        return [0.0; N];
    }
    values.map(|v| v / norm)
}

/// Power ratio in dB, floored at `DB_FLOOR`.
pub(super) fn power_db(power: f32) -> f32 {
    crate::features::to_db(power.max(0.0).sqrt())
}
