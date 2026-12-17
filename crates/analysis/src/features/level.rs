//! Duration, peak, RMS and integrated loudness.

use super::types::Biquad;
use crate::config::{
    DB_FLOOR, EPSILON, K_HIGHPASS_HZ, K_HIGHPASS_Q, K_SHELF_BAND_EXPONENT, K_SHELF_GAIN_DB,
    K_SHELF_HZ, K_SHELF_Q, LUFS_ABSOLUTE_GATE, LUFS_BLOCK_SECS, LUFS_OFFSET, LUFS_RELATIVE_GATE,
    LUFS_STEP_SECS,
};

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

/// Integrated loudness of several front channels, after ITU-R BS.1770-4:
/// the K-weighted mean squares of the channels (each weighted 1.0, as for
/// left and right) are summed per block before gating. Channels are cut to
/// the shortest. Every multichannel loudness in the workspace goes through
/// here, so renders, reports and mix analysis agree.
pub fn integrated_loudness_channels(channels: &[&[f32]], sample_rate: u32) -> Option<f32> {
    let block = (LUFS_BLOCK_SECS * f64::from(sample_rate)) as usize;
    let step = (LUFS_STEP_SECS * f64::from(sample_rate)) as usize;
    let length = channels.iter().map(|channel| channel.len()).min()?;
    if block == 0 || step == 0 || length < block {
        return None;
    }
    let mut squares = vec![0.0_f32; length];
    for channel in channels {
        for (sum, square) in squares
            .iter_mut()
            .zip(k_weighted_squares(&channel[..length], sample_rate))
        {
            *sum += square;
        }
    }
    let powers: Vec<f64> = (0..=(squares.len() - block) / step)
        .map(|index| {
            let slice = &squares[index * step..index * step + block];
            slice.iter().map(|value| f64::from(*value)).sum::<f64>() / block as f64
        })
        .collect();
    let gated_mean = |threshold: f64| {
        let kept: Vec<f64> = powers
            .iter()
            .copied()
            .filter(|power| loudness(*power) > threshold)
            .collect();
        (!kept.is_empty()).then(|| kept.iter().sum::<f64>() / kept.len() as f64)
    };
    let absolute = gated_mean(LUFS_ABSOLUTE_GATE)?;
    let relative = gated_mean(loudness(absolute) + LUFS_RELATIVE_GATE)?;
    Some(loudness(relative) as f32)
}

pub(crate) fn to_db(amplitude: f32) -> f32 {
    if amplitude <= EPSILON {
        return DB_FLOOR;
    }
    (20.0 * amplitude.log10()).max(DB_FLOOR)
}

fn loudness(power: f64) -> f64 {
    LUFS_OFFSET + 10.0 * power.max(f64::from(EPSILON)).log10()
}

/// Squared K-weighted signal, filtered in f64 and stored as f32 to halve memory.
fn k_weighted_squares(samples: &[f32], sample_rate: u32) -> Vec<f32> {
    let rate = f64::from(sample_rate);
    let shelf = {
        let k = (std::f64::consts::PI * K_SHELF_HZ / rate).tan();
        let vh = 10_f64.powf(K_SHELF_GAIN_DB / 20.0);
        let vb = vh.powf(K_SHELF_BAND_EXPONENT);
        let a0 = 1.0 + k / K_SHELF_Q + k * k;
        Biquad {
            b: [
                (vh + vb * k / K_SHELF_Q + k * k) / a0,
                2.0 * (k * k - vh) / a0,
                (vh - vb * k / K_SHELF_Q + k * k) / a0,
            ],
            a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / K_SHELF_Q + k * k) / a0],
        }
    };
    let highpass = {
        let k = (std::f64::consts::PI * K_HIGHPASS_HZ / rate).tan();
        let a0 = 1.0 + k / K_HIGHPASS_Q + k * k;
        Biquad {
            b: [1.0, -2.0, 1.0],
            a: [
                2.0 * (k * k - 1.0) / a0,
                (1.0 - k / K_HIGHPASS_Q + k * k) / a0,
            ],
        }
    };
    let first = filter(samples.iter().map(|sample| f64::from(*sample)), shelf);
    filter(first, highpass)
        .map(|value| (value * value) as f32)
        .collect()
}

/// Direct form I.
fn filter(input: impl Iterator<Item = f64>, coefficients: Biquad) -> impl Iterator<Item = f64> {
    let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
    input.map(move |x0| {
        let [b0, b1, b2] = coefficients.b;
        let [a1, a2] = coefficients.a;
        let y0 = b0 * x0 + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
        (x2, x1, y2, y1) = (x1, x0, y1, y0);
        y0
    })
}
