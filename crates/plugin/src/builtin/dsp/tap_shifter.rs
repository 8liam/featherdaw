//! The read taps of a delay-line pitch shifter.
//!
//! Two taps half a window apart read a delay line at a delay that a phasor
//! sweeps through the window, at the speed that turns the delay change into
//! the wanted pitch ratio. Hann gains fade each tap out where its delay
//! wraps, and the two gains always sum to one. The mean delay is half a
//! window.

use super::config::PI;
use super::delay_line::DelayLine;

/// Phasor state shared by every channel of one shifter.
#[derive(Debug, Clone, Copy)]
pub(in crate::builtin) struct TapShifter {
    /// Half the window, in frames. The window is always twice this.
    half: usize,
    phase: f64,
}

/// Gains and fractional delays of the two taps for one frame.
#[derive(Debug, Clone, Copy)]
pub(in crate::builtin) struct Taps {
    gains: [f32; 2],
    delays: [f32; 2],
}

impl Taps {
    /// The shifted sample of `line`, read after the frame's push.
    #[inline]
    pub(in crate::builtin) fn read(&self, line: &DelayLine) -> f32 {
        self.gains[0] * line.read_frac(self.delays[0])
            + self.gains[1] * line.read_frac(self.delays[1])
    }
}

impl Default for TapShifter {
    fn default() -> Self {
        Self {
            half: 1,
            phase: 0.0,
        }
    }
}

impl TapShifter {
    /// Sets half the window in frames, at least one.
    pub(in crate::builtin) fn set_half(&mut self, half: usize) {
        self.half = half.max(1);
    }

    /// Half the window: the mean delay and so the latency, in frames.
    pub(in crate::builtin) fn half(&self) -> usize {
        self.half
    }

    pub(in crate::builtin) fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Phasor step per frame for `ratio`: the delay falls by `ratio - 1`
    /// frames per frame, over a window.
    pub(in crate::builtin) fn speed(&self, ratio: f64) -> f64 {
        (1.0 - ratio) / (2 * self.half) as f64
    }

    /// The taps of the current frame.
    #[inline]
    pub(in crate::builtin) fn taps(&self) -> Taps {
        let window = (2 * self.half) as f64;
        let phases = [self.phase, (self.phase + 0.5).fract()];
        Taps {
            gains: phases.map(|tap| (PI * tap).sin().powi(2) as f32),
            delays: phases.map(|tap| (1.0 + tap * window) as f32),
        }
    }

    /// Moves to the next frame at `speed` (from `speed`).
    #[inline]
    pub(in crate::builtin) fn advance(&mut self, speed: f64) {
        self.phase = (self.phase + speed).rem_euclid(1.0);
    }
}
