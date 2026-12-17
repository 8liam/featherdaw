//! Spectral shape: centroid, rolloff, band shares, flatness.

use super::key::chroma_peakiness;
use super::spectrum::for_each_frame;
use super::types::{EnvelopeFeatures, FrameLayout};
use crate::config::{
    BODY_BAND_HZ, EPSILON, FLATNESS_EDGE_SHARE, FLATNESS_MIN_BAND_HZ, HIGH_BAND_HZ, LOW_BAND_HZ,
    ONSET_FRAME_SECS, ONSET_HOP_FRACTION, ROLLOFF_FRACTION,
};
use crate::error::AnalysisError;
use crate::types::SpectralFeatures;

/// Spectral features from the long-term power spectrum, plus envelope and chroma figures.
///
/// Centroid, rolloff and band shares come from the power spectrum summed
/// over all frames, so loud frames dominate. Flatness (geometric over
/// arithmetic mean of power) is taken on the same long-term spectrum, but
/// only between the frequencies holding the lowest and highest
/// `FLATNESS_EDGE_SHARE` of energy, widened to at least one octave and
/// `FLATNESS_MIN_BAND_HZ`. Real
/// samples are band-limited, and the empty bins outside their band would
/// make every noise read as a tone.
pub fn spectral_summary(
    samples: &[f32],
    sample_rate: u32,
    envelope: EnvelopeFeatures,
    chroma: &[f32; 12],
) -> Result<SpectralFeatures, AnalysisError> {
    let layout = FrameLayout::for_duration(sample_rate, ONSET_FRAME_SECS, ONSET_HOP_FRACTION);
    let mut total = vec![0.0_f64; layout.size / 2 + 1];
    for_each_frame(samples, layout, |magnitudes| {
        for (slot, magnitude) in total.iter_mut().zip(magnitudes) {
            *slot += f64::from(magnitude * magnitude);
        }
    })?;

    let hz = |bin: usize| layout.bin_hz(bin, sample_rate);
    let min_band_bins = (FLATNESS_MIN_BAND_HZ / hz(1).max(EPSILON)).ceil() as usize;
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
        flatness: band_flatness(&total, energy, min_band_bins),
        decay_secs: envelope.decay_secs,
        tail_ratio: envelope.tail_ratio,
        chroma_peakiness: chroma_peakiness(chroma),
        peak_secs: envelope.peak_secs,
        early_ratio: envelope.early_ratio,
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

/// Flatness of `total` inside its energy band; 0 for silence.
fn band_flatness(total: &[f64], energy: f64, min_bins: usize) -> f32 {
    if energy <= f64::from(EPSILON) {
        return 0.0;
    }
    let edge = |share: f32| {
        let target = energy * f64::from(share);
        let mut running = 0.0;
        total
            .iter()
            .position(|power| {
                running += power;
                running >= target
            })
            .unwrap_or(total.len() - 1)
    };
    let top = edge(1.0 - FLATNESS_EDGE_SHARE).max(1);
    let low = edge(FLATNESS_EDGE_SHARE).min(top / 2).max(1);
    let high = top.max(low + min_bins).min(total.len() - 1);
    let band = &total[low..=high];
    let bins = band.len() as f64;
    let arithmetic = band.iter().sum::<f64>() / bins;
    if arithmetic <= f64::from(EPSILON) {
        return 0.0;
    }
    let geometric = (band
        .iter()
        .map(|power| (power + f64::from(EPSILON)).ln())
        .sum::<f64>()
        / bins)
        .exp();
    (geometric / arithmetic).min(1.0) as f32
}
