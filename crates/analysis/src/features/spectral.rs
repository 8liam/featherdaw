//! Spectral shape: centroid, rolloff, band shares, flatness.

use super::envelope::EnvelopeFeatures;
use super::key::chroma_peakiness;
use super::spectrum::{FrameLayout, for_each_frame};
use crate::config::{
    BODY_BAND_HZ, EPSILON, HIGH_BAND_HZ, LOW_BAND_HZ, ONSET_FRAME_SECS, ONSET_HOP_FRACTION,
    ROLLOFF_FRACTION,
};
use crate::error::AnalysisError;
use crate::types::SpectralFeatures;

/// Spectral features from the long-term power spectrum, plus envelope and chroma figures.
///
/// Centroid, rolloff and band shares come from the power spectrum summed
/// over all frames, so loud frames dominate. Flatness (geometric over
/// arithmetic mean of power) is averaged per frame, weighted by frame energy.
pub fn spectral_summary(
    samples: &[f32],
    sample_rate: u32,
    envelope: EnvelopeFeatures,
    chroma: &[f32; 12],
) -> Result<SpectralFeatures, AnalysisError> {
    let layout = FrameLayout::for_duration(sample_rate, ONSET_FRAME_SECS, ONSET_HOP_FRACTION);
    let mut total = vec![0.0_f64; layout.size / 2 + 1];
    let (mut flatness_sum, mut energy_sum) = (0.0_f64, 0.0_f64);
    for_each_frame(samples, layout, |magnitudes| {
        let mut energy = 0.0_f64;
        let mut log_sum = 0.0_f64;
        for (slot, magnitude) in total.iter_mut().zip(magnitudes) {
            let power = f64::from(magnitude * magnitude);
            *slot += power;
            energy += power;
            log_sum += (power + f64::from(EPSILON)).ln();
        }
        let bins = magnitudes.len().max(1) as f64;
        let arithmetic = energy / bins;
        if arithmetic > f64::from(EPSILON) {
            let geometric = (log_sum / bins).exp();
            flatness_sum += (geometric / arithmetic).min(1.0) * energy;
            energy_sum += energy;
        }
    })?;

    let hz = |bin: usize| layout.bin_hz(bin, sample_rate);
    let energy: f64 = total.iter().sum();
    let share = |range: std::ops::Range<f32>| -> f32 {
        if energy <= f64::from(EPSILON) {
            return 0.0;
        }
        let inside: f64 = (0..total.len())
            .filter(|bin| range.contains(&hz(*bin)))
            .map(|bin| total[bin])
            .sum();
        (inside / energy) as f32
    };
    let centroid = if energy > f64::from(EPSILON) {
        total
            .iter()
            .enumerate()
            .map(|(bin, power)| f64::from(hz(bin)) * power)
            .sum::<f64>()
            / energy
    } else {
        0.0
    };
    Ok(SpectralFeatures {
        centroid_hz: centroid as f32,
        rolloff_hz: rolloff(&total, energy).map_or(0.0, hz),
        low_band_ratio: share(0.0..LOW_BAND_HZ),
        body_band_ratio: share(LOW_BAND_HZ..BODY_BAND_HZ),
        high_band_ratio: share(HIGH_BAND_HZ..f32::MAX),
        flatness: if energy_sum > 0.0 {
            (flatness_sum / energy_sum) as f32
        } else {
            0.0
        },
        decay_secs: envelope.decay_secs,
        tail_ratio: envelope.tail_ratio,
        chroma_peakiness: chroma_peakiness(chroma),
    })
}

fn rolloff(total: &[f64], energy: f64) -> Option<usize> {
    if energy <= f64::from(EPSILON) {
        return None;
    }
    let target = energy * f64::from(ROLLOFF_FRACTION);
    let mut running = 0.0;
    total.iter().position(|power| {
        running += power;
        running >= target
    })
}
