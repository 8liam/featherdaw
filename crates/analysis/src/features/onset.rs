//! Onset envelope and transient detection.

use super::spectrum::for_each_frame;
use super::types::{FrameLayout, OnsetAnalysis};
use crate::config::{
    FLUX_LOG_GAIN, FLUX_MAGNITUDE_FLOOR, ONSET_DELTA, ONSET_FRAME_SECS, ONSET_HOP_FRACTION,
    ONSET_MEAN_RADIUS, ONSET_MIN_GAP_SECS, ONSET_PEAK_RADIUS,
};
use crate::error::AnalysisError;

impl OnsetAnalysis {
    /// Number of onsets, saturating at `u32::MAX`.
    pub fn count(&self) -> u32 {
        u32::try_from(self.onset_times.len()).unwrap_or(u32::MAX)
    }
}

/// Spectral-flux onset envelope plus peak-picked onsets.
///
/// Flux is the sum of positive changes in `ln(1 + g * magnitude)` between
/// frames, with magnitudes under -80 dBFS ignored
/// (about 46 ms window, 11.6 ms hop at 44.1 kHz). An onset is a local
/// maximum over +/-3 frames that beats the moving mean by 7 % of the largest
/// flux, at least 50 ms after the last onset. Soft attacks (pads, bowed
/// strings) and dense rolls are undercounted; flams closer than 50 ms merge.
pub fn onset_analysis(samples: &[f32], sample_rate: u32) -> Result<OnsetAnalysis, AnalysisError> {
    let layout = FrameLayout::for_duration(sample_rate, ONSET_FRAME_SECS, ONSET_HOP_FRACTION);
    let mut previous: Option<Vec<f32>> = None;
    let mut envelope = Vec::new();
    for_each_frame(samples, layout, |magnitudes| {
        let compressed: Vec<f32> = magnitudes
            .iter()
            .map(|magnitude| (FLUX_LOG_GAIN * (magnitude - FLUX_MAGNITUDE_FLOOR).max(0.0)).ln_1p())
            .collect();
        // The first frame compares against silence, so a hit at time zero counts.
        let flux = previous.as_ref().map_or(compressed.iter().sum(), |last| {
            compressed
                .iter()
                .zip(last)
                .map(|(now, before)| (now - before).max(0.0))
                .sum()
        });
        envelope.push(flux);
        previous = Some(compressed);
    })?;
    let hop_secs = layout.hop_secs(sample_rate);
    let onset_times = onset_times(&envelope, hop_secs, ONSET_DELTA);
    Ok(OnsetAnalysis {
        envelope,
        hop_secs,
        onset_times,
    })
}

/// Onsets of an envelope in seconds. `delta` is the margin a peak needs over
/// the moving mean, as a fraction of the largest flux.
pub(crate) fn onset_times(envelope: &[f32], hop_secs: f32, delta: f32) -> Vec<f32> {
    pick_peaks(envelope, hop_secs, delta)
        .into_iter()
        .map(|frame| frame as f32 * hop_secs)
        .collect()
}

pub(crate) fn pick_peaks(envelope: &[f32], hop_secs: f32, delta: f32) -> Vec<usize> {
    let largest = envelope.iter().copied().fold(0.0_f32, f32::max);
    if largest <= 0.0 {
        return Vec::new();
    }
    let delta = delta * largest;
    let min_gap = (ONSET_MIN_GAP_SECS / hop_secs).ceil() as usize;
    let mut picked: Vec<usize> = Vec::new();
    for (frame, value) in envelope.iter().copied().enumerate() {
        let near = window(envelope, frame, ONSET_PEAK_RADIUS);
        if near.iter().any(|other| *other > value) {
            continue;
        }
        let around = window(envelope, frame, ONSET_MEAN_RADIUS);
        let mean = around.iter().sum::<f32>() / around.len() as f32;
        if value < mean + delta {
            continue;
        }
        if picked.last().is_some_and(|last| frame - last < min_gap) {
            continue;
        }
        picked.push(frame);
    }
    picked
}

fn window(values: &[f32], centre: usize, radius: usize) -> &[f32] {
    let start = centre.saturating_sub(radius);
    let end = (centre + radius + 1).min(values.len());
    &values[start..end]
}
