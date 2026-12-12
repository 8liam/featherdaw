//! Levels, band balance, spectral tilt, stereo width and texture.

use super::config::{
    CENTROID_GATE_DB, SUSTAIN_WINDOW_SECS, TILT_BANDS_PER_OCTAVE, TILT_MAX_HZ, TILT_MIN_HZ,
};
use super::frames::{LongFrames, ShortFrames};
use super::stats::{power_db, unit};
use super::types::{BAND_COUNT, BandLevels, LoudnessInfo, TextureInfo};
use crate::config::{DB_FLOOR, EPSILON};
use crate::features::{integrated_loudness_channels, peak_dbfs, to_db};

/// Levels of a stereo span, both channels counted.
pub(super) fn loudness(left: &[f32], right: &[f32], sample_rate: u32) -> LoudnessInfo {
    let peak = peak_dbfs(left).max(peak_dbfs(right));
    let count = left.len() + right.len();
    let rms = if count == 0 {
        DB_FLOOR
    } else {
        let sum: f64 = left
            .iter()
            .chain(right)
            .map(|s| f64::from(*s).powi(2))
            .sum();
        to_db((sum / count as f64).sqrt() as f32)
    };
    LoudnessInfo {
        integrated_lufs: integrated_loudness_channels(&[left, right], sample_rate),
        peak_dbfs: peak,
        rms_dbfs: rms,
        crest_db: peak - rms,
    }
}

/// Band powers as dB under the loudest band; all `DB_FLOOR` for silence.
pub(super) fn band_levels(power: &[f32; BAND_COUNT]) -> BandLevels {
    let loudest = power.iter().copied().fold(0.0_f32, f32::max);
    let level = |p: f32| {
        if loudest <= EPSILON {
            DB_FLOOR
        } else {
            (power_db(p) - power_db(loudest)).max(DB_FLOOR)
        }
    };
    let [sub, bass, low_mid, mid, high_mid, air] = power.map(level);
    BandLevels {
        sub,
        bass,
        low_mid,
        mid,
        high_mid,
        air,
    }
}

/// Band power summed over long frames `range`.
pub(super) fn band_power(long: &LongFrames, range: std::ops::Range<usize>) -> [f32; BAND_COUNT] {
    let mut total = [0.0_f32; BAND_COUNT];
    for frame in long.bands.get(range).unwrap_or(&[]) {
        for (sum, value) in total.iter_mut().zip(frame) {
            *sum += value;
        }
    }
    total
}

/// Slope in dB per octave of the mean power spectral density (per Hz) over
/// `TILT_MIN_HZ..TILT_MAX_HZ`, by least squares over fractional-octave
/// bands. White noise reads 0, pink noise -3.
pub(super) fn tilt(long: &LongFrames) -> f32 {
    let octaves = (TILT_MAX_HZ / TILT_MIN_HZ).log2();
    let bands = (octaves * TILT_BANDS_PER_OCTAVE).floor() as usize;
    let half = 0.5 / TILT_BANDS_PER_OCTAVE;
    let points: Vec<(f32, f32)> = (0..bands)
        .filter_map(|band| {
            let position = (band as f32 + 0.5) / TILT_BANDS_PER_OCTAVE;
            let centre = TILT_MIN_HZ * 2_f32.powf(position);
            let low = (centre * 2_f32.powf(-half) / long.bin_hz).ceil() as usize;
            let high = (centre * 2_f32.powf(half) / long.bin_hz).floor() as usize;
            let slice = long.mean_power.get(low..=high)?;
            if slice.is_empty() {
                return None;
            }
            let density = slice.iter().sum::<f32>() / slice.len() as f32;
            (density > EPSILON).then(|| (position, power_db(density)))
        })
        .collect();
    if points.len() < 2 {
        return 0.0;
    }
    let count = points.len() as f32;
    let mean_x = points.iter().map(|p| p.0).sum::<f32>() / count;
    let mean_y = points.iter().map(|p| p.1).sum::<f32>() / count;
    let (mut covariance, mut variance) = (0.0, 0.0);
    for (x, y) in &points {
        covariance += (x - mean_x) * (y - mean_y);
        variance += (x - mean_x).powi(2);
    }
    if variance <= EPSILON {
        0.0
    } else {
        covariance / variance
    }
}

/// Side energy over mid energy, 0 for mono or silence.
pub(super) fn stereo_width(left: &[f32], right: &[f32]) -> f32 {
    let (mut mid, mut side) = (0.0_f64, 0.0_f64);
    for (l, r) in left.iter().zip(right) {
        mid += f64::from(l + r).powi(2);
        side += f64::from(l - r).powi(2);
    }
    if mid <= f64::from(EPSILON) {
        return 0.0;
    }
    (side / mid) as f32
}

/// Centroid, sustain and onset rate.
///
/// The centroid is averaged over frames within `CENTROID_GATE_DB` of the
/// loudest. Sustain is the energy under the running minimum over
/// `SUSTAIN_WINDOW_SECS`, over all energy: steady pads near 1, dry drums
/// near 0.
pub(super) fn texture(short: &ShortFrames, onsets: usize, duration: f64) -> TextureInfo {
    let loudest = short.energy.iter().copied().fold(0.0_f32, f32::max);
    let gate = loudest * 10_f32.powf(CENTROID_GATE_DB / 10.0);
    let kept: Vec<f32> = short
        .energy
        .iter()
        .zip(&short.centroid)
        .filter(|(energy, _)| **energy > gate && **energy > EPSILON)
        .map(|(_, centroid)| *centroid)
        .collect();
    let centroid = if kept.is_empty() {
        0.0
    } else {
        kept.iter().sum::<f32>() / kept.len() as f32
    };
    let radius = (SUSTAIN_WINDOW_SECS / short.hop_secs.max(EPSILON)).round() as usize;
    let total: f64 = short.energy.iter().map(|e| f64::from(*e)).sum();
    let floor: f64 = (0..short.energy.len())
        .map(|index| {
            let start = index.saturating_sub(radius);
            let end = (index + radius + 1).min(short.energy.len());
            short.energy.get(start..end).map_or(0.0, |w| {
                f64::from(w.iter().copied().fold(f32::MAX, f32::min))
            })
        })
        .sum();
    TextureInfo {
        centroid_hz: centroid,
        sustain: if total > 0.0 {
            unit((floor / total) as f32)
        } else {
            0.0
        },
        onset_rate: if duration > 0.0 {
            (onsets as f64 / duration) as f32
        } else {
            0.0
        },
    }
}
