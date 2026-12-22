//! Integrated loudness.

mod config;

use config::*;

/// Biquad coefficients, normalized so a0 = 1.
#[derive(Debug, Clone, Copy)]
struct Biquad {
    /// Feed-forward b0, b1, b2.
    b: [f64; 3],
    /// Feedback a1, a2.
    a: [f64; 2],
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

fn loudness(power: f64) -> f64 {
    LUFS_OFFSET + 10.0 * power.max(EPSILON).log10()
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
