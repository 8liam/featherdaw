//! Momentary loudness of the master output while it plays: ITU-R BS.1770
//! K-weighting over a 400 ms window that moves in 100 ms steps. Fixed size,
//! so the audio thread never allocates.

use crate::config::{
    LOUDNESS_ABSOLUTE_GATE_LUFS, LOUDNESS_BLOCK_STEPS, LOUDNESS_OFFSET_DB,
    LOUDNESS_STEPS_PER_SECOND, OUTPUT_CHANNELS,
};
use crate::export::loudness::{Biquad, k_weighting};

/// Running momentary loudness of one stereo stream.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LiveLoudness {
    filters: [[Biquad; 2]; OUTPUT_CHANNELS],
    /// Frames in one 100 ms step.
    step_frames: u32,
    step_fill: u32,
    step_energy: f64,
    /// Mean power of the last finished steps, as a ring.
    recent: [f64; LOUDNESS_BLOCK_STEPS],
    head: usize,
    /// Finished steps, up to `LOUDNESS_BLOCK_STEPS`.
    filled: usize,
}

impl LiveLoudness {
    pub(crate) fn new(sample_rate: u32) -> Self {
        let rate = sample_rate.max(1);
        Self {
            filters: [k_weighting(f64::from(rate)); OUTPUT_CHANNELS],
            step_frames: (rate / LOUDNESS_STEPS_PER_SECOND).max(1),
            step_fill: 0,
            step_energy: 0.0,
            recent: [0.0; LOUDNESS_BLOCK_STEPS],
            head: 0,
            filled: 0,
        }
    }

    /// Feeds interleaved stereo frames.
    pub(crate) fn feed(&mut self, frames: &[[f32; OUTPUT_CHANNELS]]) {
        for frame in frames {
            for (sample, [shelf, high_pass]) in frame.iter().zip(&mut self.filters) {
                let weighted = high_pass.process(shelf.process(f64::from(*sample)));
                self.step_energy += weighted * weighted;
            }
            self.step_fill += 1;
            if self.step_fill == self.step_frames {
                self.recent[self.head] = self.step_energy / f64::from(self.step_frames);
                self.head = (self.head + 1) % LOUDNESS_BLOCK_STEPS;
                self.filled = (self.filled + 1).min(LOUDNESS_BLOCK_STEPS);
                self.step_fill = 0;
                self.step_energy = 0.0;
            }
        }
    }

    /// Loudness of the last 400 ms in LUFS, or none below the absolute gate
    /// or before 400 ms have been fed.
    pub(crate) fn momentary(&self) -> Option<f32> {
        if self.filled < LOUDNESS_BLOCK_STEPS {
            return None;
        }
        let power = self.recent.iter().sum::<f64>() / LOUDNESS_BLOCK_STEPS as f64;
        let lufs = LOUDNESS_OFFSET_DB + 10.0 * power.max(f64::MIN_POSITIVE).log10();
        (lufs >= LOUDNESS_ABSOLUTE_GATE_LUFS).then_some(lufs as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: u32 = 48_000;

    fn sine(frequency: f64, amplitude: f64, frames: usize) -> Vec<[f32; OUTPUT_CHANNELS]> {
        (0..frames)
            .map(|n| {
                let phase = std::f64::consts::TAU * frequency * n as f64 / f64::from(RATE);
                let sample = (amplitude * phase.sin()) as f32;
                [sample, sample]
            })
            .collect()
    }

    #[test]
    fn waits_for_a_full_window() {
        let mut meter = LiveLoudness::new(RATE);
        meter.feed(&sine(1_000.0, 0.5, RATE as usize / 4));
        assert_eq!(meter.momentary(), None);
    }

    #[test]
    fn a_full_scale_1k_sine_in_both_channels_reads_about_0_lufs() {
        // BS.1770: a 0 dBFS 1 kHz sine in one channel reads -3.01 LUFS, so
        // two channels read about 0 LUFS.
        let mut meter = LiveLoudness::new(RATE);
        meter.feed(&sine(1_000.0, 1.0, RATE as usize));
        let lufs = meter.momentary().expect("loud enough");
        assert!((lufs - 0.0).abs() < 0.3, "{lufs}");
    }

    #[test]
    fn silence_is_gated() {
        let mut meter = LiveLoudness::new(RATE);
        meter.feed(&vec![[0.0; OUTPUT_CHANNELS]; RATE as usize]);
        assert_eq!(meter.momentary(), None);
    }
}
