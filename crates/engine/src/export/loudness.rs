//! ITU-R BS.1770-4 loudness: K-weighted, gated integrated loudness and an
//! oversampled true-peak reading, fed block by block.

use crate::config::{
    K_HIGH_PASS_HZ, K_HIGH_PASS_Q, K_SHELF_BAND_EXPONENT, K_SHELF_GAIN_DB, K_SHELF_HZ, K_SHELF_Q,
    LOUDNESS_ABSOLUTE_GATE_LUFS, LOUDNESS_BLOCK_STEPS, LOUDNESS_OFFSET_DB,
    LOUDNESS_RELATIVE_GATE_LU, LOUDNESS_STEPS_PER_SECOND, TRUE_PEAK_1X_RATE, TRUE_PEAK_2X_RATE,
    TRUE_PEAK_FACTOR_HIGH, TRUE_PEAK_FACTOR_LOW, TRUE_PEAK_TAPS,
};
use crate::types::LoudnessReading;

/// One direct form I biquad.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Biquad {
    b: [f64; 3],
    a: [f64; 2],
    x: [f64; 2],
    y: [f64; 2],
}

impl Biquad {
    pub(crate) fn process(&mut self, input: f64) -> f64 {
        let out = self.b[0] * input + self.b[1] * self.x[0] + self.b[2] * self.x[1]
            - self.a[0] * self.y[0]
            - self.a[1] * self.y[1];
        self.x = [input, self.x[0]];
        self.y = [out, self.y[0]];
        out
    }
}

/// The two K-weighting stages at `rate`, as libebur128 derives them.
pub(crate) fn k_weighting(rate: f64) -> [Biquad; 2] {
    let k = (std::f64::consts::PI * K_SHELF_HZ / rate).tan();
    let vh = 10_f64.powf(K_SHELF_GAIN_DB / 20.0);
    let vb = vh.powf(K_SHELF_BAND_EXPONENT);
    let a0 = 1.0 + k / K_SHELF_Q + k * k;
    let shelf = Biquad {
        b: [
            (vh + vb * k / K_SHELF_Q + k * k) / a0,
            2.0 * (k * k - vh) / a0,
            (vh - vb * k / K_SHELF_Q + k * k) / a0,
        ],
        a: [2.0 * (k * k - 1.0) / a0, (1.0 - k / K_SHELF_Q + k * k) / a0],
        ..Biquad::default()
    };
    let k = (std::f64::consts::PI * K_HIGH_PASS_HZ / rate).tan();
    let a0 = 1.0 + k / K_HIGH_PASS_Q + k * k;
    let high_pass = Biquad {
        b: [1.0, -2.0, 1.0],
        a: [
            2.0 * (k * k - 1.0) / a0,
            (1.0 - k / K_HIGH_PASS_Q + k * k) / a0,
        ],
        ..Biquad::default()
    };
    [shelf, high_pass]
}

/// Polyphase windowed-sinc interpolator: `factor` phases of
/// `TRUE_PEAK_TAPS` taps, each phase with unity gain at DC.
fn interpolator(factor: usize) -> Vec<[f64; TRUE_PEAK_TAPS]> {
    let length = factor * TRUE_PEAK_TAPS;
    let centre = (length as f64 - 1.0) / 2.0;
    let tap = |n: usize| {
        let t = (n as f64 - centre) / factor as f64;
        let sinc = if t.abs() < f64::EPSILON {
            1.0
        } else {
            (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t)
        };
        // Blackman window over the whole filter.
        let w = std::f64::consts::TAU * n as f64 / (length as f64 - 1.0);
        sinc * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
    };
    (0..factor)
        .map(|phase| {
            let mut taps = [0.0; TRUE_PEAK_TAPS];
            for (k, value) in taps.iter_mut().enumerate() {
                *value = tap(k * factor + phase);
            }
            let sum: f64 = taps.iter().sum();
            taps.iter_mut().for_each(|value| *value /= sum);
            taps
        })
        .collect()
}

/// One channel's filter state.
#[derive(Debug, Clone)]
struct Channel {
    k: [Biquad; 2],
    /// The last `TRUE_PEAK_TAPS` inputs, newest at `head`.
    history: [f64; TRUE_PEAK_TAPS],
    head: usize,
}

/// Measures interleaved audio as it is rendered.
#[derive(Debug, Clone)]
pub struct LoudnessMeter {
    channels: Vec<Channel>,
    phases: Vec<[f64; TRUE_PEAK_TAPS]>,
    /// Frames in one 100 ms sub-block.
    step_frames: u64,
    /// Frames and K-weighted energy summed over channels in the open sub-block.
    step_fill: u64,
    step_energy: f64,
    /// Energy of the last finished sub-blocks, oldest first.
    recent: Vec<f64>,
    /// Mean power of every finished 400 ms gating block.
    blocks: Vec<f64>,
    true_peak: f64,
}

impl LoudnessMeter {
    /// A meter for `channels` interleaved channels at `sample_rate`.
    pub fn new(channels: u16, sample_rate: u32) -> Self {
        let rate = sample_rate.max(1);
        let factor = if rate >= TRUE_PEAK_1X_RATE {
            1
        } else if rate >= TRUE_PEAK_2X_RATE {
            TRUE_PEAK_FACTOR_HIGH
        } else {
            TRUE_PEAK_FACTOR_LOW
        };
        let channel = Channel {
            k: k_weighting(f64::from(rate)),
            history: [0.0; TRUE_PEAK_TAPS],
            head: 0,
        };
        Self {
            channels: vec![channel; usize::from(channels.max(1))],
            phases: interpolator(factor),
            step_frames: u64::from((rate / LOUDNESS_STEPS_PER_SECOND).max(1)),
            step_fill: 0,
            step_energy: 0.0,
            recent: Vec::with_capacity(LOUDNESS_BLOCK_STEPS),
            blocks: Vec::new(),
            true_peak: 0.0,
        }
    }

    /// Feeds interleaved samples. A trailing partial frame is ignored.
    pub fn push(&mut self, samples: &[f32]) {
        let count = self.channels.len();
        for frame in samples.chunks_exact(count) {
            for (channel, &sample) in self.channels.iter_mut().zip(frame) {
                let input = f64::from(sample);
                let shelved = channel.k[0].process(input);
                let weighted = channel.k[1].process(shelved);
                self.step_energy += weighted * weighted;
                channel.head = (channel.head + 1) % TRUE_PEAK_TAPS;
                channel.history[channel.head] = input;
                for taps in &self.phases {
                    let mut value = 0.0;
                    for (k, tap) in taps.iter().enumerate() {
                        let index = (channel.head + TRUE_PEAK_TAPS - k) % TRUE_PEAK_TAPS;
                        value += tap * channel.history[index];
                    }
                    self.true_peak = self.true_peak.max(value.abs());
                }
            }
            self.step_fill += 1;
            if self.step_fill == self.step_frames {
                self.finish_step();
            }
        }
    }

    fn finish_step(&mut self) {
        if self.recent.len() == LOUDNESS_BLOCK_STEPS {
            self.recent.remove(0);
        }
        self.recent.push(self.step_energy);
        self.step_energy = 0.0;
        self.step_fill = 0;
        if self.recent.len() == LOUDNESS_BLOCK_STEPS {
            let energy: f64 = self.recent.iter().sum();
            let frames = (self.step_frames * LOUDNESS_BLOCK_STEPS as u64) as f64;
            self.blocks.push(energy / frames);
        }
    }

    /// Integrated loudness and true peak of everything fed so far.
    pub fn reading(&self) -> LoudnessReading {
        let true_peak_dbtp = (self.true_peak > 0.0).then(|| (20.0 * self.true_peak.log10()) as f32);
        LoudnessReading {
            integrated_lufs: self.integrated().map(|lufs| lufs as f32),
            true_peak_dbtp,
        }
    }

    fn integrated(&self) -> Option<f64> {
        let above = |gate: f64| {
            let kept: Vec<f64> = self
                .blocks
                .iter()
                .copied()
                .filter(|power| loudness(*power) > gate)
                .collect();
            (!kept.is_empty()).then(|| kept.iter().sum::<f64>() / kept.len() as f64)
        };
        let absolute = above(LOUDNESS_ABSOLUTE_GATE_LUFS)?;
        let relative = loudness(absolute) + LOUDNESS_RELATIVE_GATE_LU;
        above(relative.max(LOUDNESS_ABSOLUTE_GATE_LUFS)).map(loudness)
    }
}

fn loudness(power: f64) -> f64 {
    LOUDNESS_OFFSET_DB + 10.0 * power.max(f64::MIN_POSITIVE).log10()
}

/// Measures a whole interleaved buffer.
pub fn measure_loudness(samples: &[f32], channels: u16, sample_rate: u32) -> LoudnessReading {
    let mut meter = LoudnessMeter::new(channels, sample_rate);
    meter.push(samples);
    meter.reading()
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    /// `seconds` of a sine at `hz` and peak `amplitude`, on the channels
    /// `on` marks, interleaved stereo.
    fn sine(hz: f64, amplitude: f64, seconds: u32, on: [bool; 2]) -> Vec<f32> {
        (0..RATE * seconds)
            .flat_map(|n| {
                let value = (amplitude
                    * (std::f64::consts::TAU * hz * f64::from(n) / f64::from(RATE)).sin())
                    as f32;
                on.map(|play| if play { value } else { 0.0 })
            })
            .collect()
    }

    fn lufs(samples: &[f32]) -> f32 {
        measure_loudness(samples, 2, RATE)
            .integrated_lufs
            .expect("loud enough")
    }

    // A 1 kHz sine of peak A has mean square A^2/2, -3.01 dB below its
    // peak, and K-weighting lifts 1 kHz by the 0.691 dB the offset takes off.
    // So one channel at -20 dBFS peak reads -23.01 LUFS, and both channels
    // sum their power to -20.0 LUFS.
    #[test]
    fn a_1khz_sine_at_minus_20_dbfs_reads_as_bs1770_predicts() {
        let stereo = lufs(&sine(1_000.0, 0.1, 5, [true, true]));
        assert!((stereo - -20.0).abs() < 0.1, "{stereo}");
        let left = lufs(&sine(1_000.0, 0.1, 5, [true, false]));
        assert!((left - -23.01).abs() < 0.1, "{left}");
    }

    #[test]
    fn gating_ignores_silence() {
        // Only the blocks that straddle the end of the tone pull it down.
        let mut samples = sine(1_000.0, 0.1, 10, [true, true]);
        samples.extend(std::iter::repeat_n(0.0, (RATE * 2 * 20) as usize));
        let gated = lufs(&samples);
        assert!((gated - -20.0).abs() < 0.25, "{gated}");
        assert_eq!(
            measure_loudness(&[0.0; 96_000], 2, RATE).integrated_lufs,
            None
        );
    }

    #[test]
    fn true_peak_finds_the_peak_between_samples() {
        // A quarter-rate sine shifted 45 degrees has its samples at 0.707 of
        // the peak, 3 dB under it.
        let samples: Vec<f32> = (0..RATE)
            .flat_map(|n| {
                let phase =
                    std::f64::consts::FRAC_PI_2 * f64::from(n) + std::f64::consts::FRAC_PI_4;
                let value = (0.5 * phase.sin()) as f32;
                [value, value]
            })
            .collect();
        let sample_peak = samples.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        assert!((20.0 * sample_peak.log10() - -9.03).abs() < 0.05);
        let true_peak = measure_loudness(&samples, 2, RATE)
            .true_peak_dbtp
            .expect("not silent");
        assert!((true_peak - -6.02).abs() < 0.5, "{true_peak}");
    }
}
