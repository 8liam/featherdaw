//! Duration, peak, RMS and integrated loudness.

use studio_media::integrated_loudness_channels;

use crate::config::{DB_FLOOR, EPSILON};

/// Length in seconds. Zero for a zero sample rate.
pub fn duration_secs(samples: &[f32], sample_rate: u32) -> f64 {
    if sample_rate == 0 {
        return 0.0;
    }
    samples.len() as f64 / f64::from(sample_rate)
}

/// Sample peak in dBFS, floored at `DB_FLOOR`. Not true peak: no oversampling.
pub fn peak_dbfs(samples: &[f32]) -> f32 {
    let peak = samples
        .iter()
        .fold(0.0_f32, |max, sample| max.max(sample.abs()));
    to_db(peak)
}

/// RMS over the whole signal in dBFS, floored at `DB_FLOOR`.
pub fn rms_dbfs(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return DB_FLOOR;
    }
    let sum: f64 = samples
        .iter()
        .map(|sample| f64::from(*sample).powi(2))
        .sum();
    to_db((sum / samples.len() as f64).sqrt() as f32)
}

/// Approximate integrated loudness in LUFS, after ITU-R BS.1770-4.
///
/// Method: K-weighting (high shelf plus high-pass, coefficients derived per
/// sample rate as in libebur128), mean square over 400 ms blocks with 75 %
/// overlap, an absolute gate at -70 LUFS and a relative gate 10 LU below.
/// The signal is treated as one front channel (weight 1.0), so a mono file
/// reads about 3 dB lower than a meter that plays it as dual mono.
/// `None` when the audio is shorter than one block or gated to silence.
pub fn integrated_loudness(samples: &[f32], sample_rate: u32) -> Option<f32> {
    integrated_loudness_channels(&[samples], sample_rate)
}

pub(crate) fn to_db(amplitude: f32) -> f32 {
    if amplitude <= EPSILON {
        return DB_FLOOR;
    }
    (20.0 * amplitude.log10()).max(DB_FLOOR)
}
