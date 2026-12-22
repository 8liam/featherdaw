//! What happens to a render between the engine and the file: level gain
//! and dither.

use crate::config::{DITHER_SEED, FULL_SCALE_24_BIT};
use crate::types::{BitDepth, LevelMode, LoudnessReading, RenderedAudio};

/// Triangular (TPDF) dither of one LSB peak, from a fixed seed.
#[derive(Debug, Clone)]
pub struct Dither {
    state: u64,
}

impl Default for Dither {
    fn default() -> Self {
        Self { state: DITHER_SEED }
    }
}

impl Dither {
    /// Uniform in [0, 1), xorshift64*.
    fn uniform(&mut self) -> f32 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        let bits = self.state.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40;
        bits as f32 / (1_u64 << 24) as f32
    }

    /// Noise to add before rounding to `full_scale` steps per unit: the sum
    /// of two uniform values, -1 to 1 LSB.
    pub fn noise(&mut self, full_scale: f32) -> f32 {
        (self.uniform() + self.uniform() - 1.0) / full_scale
    }
}

/// Integer steps per unit of an integer bit depth; `None` for float.
pub fn full_scale(depth: BitDepth) -> Option<f32> {
    match depth {
        BitDepth::Sixteen => Some(f32::from(i16::MAX)),
        BitDepth::TwentyFour => Some(FULL_SCALE_24_BIT),
        BitDepth::Float32 => None,
    }
}

/// Adds TPDF dither for `depth` to `samples`, ready to round. Float depth
/// is left untouched: nothing is reduced.
pub fn apply_dither(samples: &mut [f32], depth: BitDepth) {
    let Some(scale) = full_scale(depth) else {
        return;
    };
    let mut dither = Dither::default();
    for sample in samples {
        *sample += dither.noise(scale);
    }
}

/// The gain in dB that `level` asks of a render with `peak` and `loudness`.
pub fn level_gain_db(level: LevelMode, peak: f32, loudness: LoudnessReading) -> f32 {
    match level {
        LevelMode::Off => 0.0,
        LevelMode::Gain { db } => db,
        LevelMode::Normalize { ceiling_db } if peak > 0.0 => ceiling_db - 20.0 * peak.log10(),
        LevelMode::Normalize { .. } => 0.0,
        LevelMode::Loudness { lufs, true_peak_db } => {
            let Some(measured) = loudness.integrated_lufs else {
                return 0.0;
            };
            let wanted = lufs - measured;
            match loudness.true_peak_dbtp {
                Some(peak) => wanted.min(true_peak_db - peak),
                None => wanted,
            }
        }
    }
}

/// Applies `level` to `audio` and updates its peak, loudness and gain.
pub fn apply_level(audio: &mut RenderedAudio, level: LevelMode) {
    let gain_db = level_gain_db(level, audio.peak, audio.loudness);
    if gain_db == 0.0 {
        return;
    }
    let gain = 10_f32.powf(gain_db / 20.0);
    audio.samples.iter_mut().for_each(|sample| *sample *= gain);
    audio.peak *= gain;
    audio.loudness = audio.loudness.with_gain(gain_db);
    audio.gain_db = gain_db;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dither_stays_within_one_lsb_and_averages_zero() {
        let mut dither = Dither::default();
        let scale = f32::from(i16::MAX);
        let noise: Vec<f32> = (0..10_000).map(|_| dither.noise(scale) * scale).collect();
        assert!(noise.iter().all(|n| n.abs() <= 1.0));
        let mean = noise.iter().sum::<f32>() / noise.len() as f32;
        assert!(mean.abs() < 0.02, "{mean}");
        assert!(noise.iter().any(|n| *n != 0.0));
    }

    #[test]
    fn float_output_is_never_dithered() {
        let mut samples = vec![0.25_f32; 64];
        apply_dither(&mut samples, BitDepth::Float32);
        assert!(samples.iter().all(|s| *s == 0.25));
        apply_dither(&mut samples, BitDepth::Sixteen);
        assert!(samples.iter().any(|s| *s != 0.25));
    }

    #[test]
    fn loudness_gain_stops_at_the_true_peak_ceiling() {
        let reading = LoudnessReading {
            integrated_lufs: Some(-20.0),
            true_peak_dbtp: Some(-8.0),
        };
        let free = LevelMode::Loudness {
            lufs: -14.0,
            true_peak_db: -1.0,
        };
        assert!((level_gain_db(free, 0.5, reading) - 6.0).abs() < 1e-5);
        let capped = LevelMode::Loudness {
            lufs: -9.0,
            true_peak_db: -1.0,
        };
        assert!((level_gain_db(capped, 0.5, reading) - 7.0).abs() < 1e-5);
        let normalize = LevelMode::Normalize { ceiling_db: 0.0 };
        assert!((level_gain_db(normalize, 0.5, reading) - 6.0206).abs() < 1e-3);
    }
}
