//! The read taps of a delay-line pitch shifter.
//!
//! Two taps half a window apart read a delay line at a delay that a phasor
//! sweeps through the window, at the speed that turns the delay change into
//! the wanted pitch ratio. Hann gains fade each tap out where its delay
//! wraps, and the two gains always sum to one. The mean delay is half a
//! window.
//!
//! Given the input's period (`set_period`), the window shrinks to a whole
//! number of double periods, so the jump a tap makes when it wraps lands on
//! the same point of the waveform, the two taps stay in phase, and the
//! crossfade does not slip. The
//! delays keep their mean of half the full window, so the latency never
//! moves. A new window waits for the moment one tap is silent and the
//! other sits at the mean delay, where it changes no delay heard.

use super::config::PI;
use super::delay_line::DelayLine;

/// Phasor state shared by every channel of one shifter.
#[derive(Debug, Clone, Copy)]
pub(in crate::builtin) struct TapShifter {
    /// Half the full window, in frames: the mean delay.
    half: usize,
    /// The window in use, at most twice `half`.
    window: f64,
    /// The window to switch to at the next silent tap.
    pending: f64,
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
            window: 2.0,
            pending: 2.0,
            phase: 0.0,
        }
    }
}

impl TapShifter {
    /// Sets half the window in frames, at least one.
    pub(in crate::builtin) fn set_half(&mut self, half: usize) {
        self.half = half.max(1);
        self.window = (2 * self.half) as f64;
        self.pending = self.window;
    }

    /// Fits the window to whole double periods of `period` frames, or to
    /// the full window for `None` or a period too long for that.
    pub(in crate::builtin) fn set_period(&mut self, period: Option<f64>) {
        let full = (2 * self.half) as f64;
        self.pending = match period.map(|period| 2.0 * period) {
            Some(cycle) if cycle > 0.0 && cycle <= full => (full / cycle).floor() * cycle,
            _ => full,
        };
    }

    /// Half the window: the mean delay and so the latency, in frames.
    pub(in crate::builtin) fn half(&self) -> usize {
        self.half
    }

    pub(in crate::builtin) fn reset(&mut self) {
        self.phase = 0.0;
        self.window = self.pending;
    }

    /// Phasor step per frame for `ratio`: the delay falls by `ratio - 1`
    /// frames per frame, over a window.
    pub(in crate::builtin) fn speed(&self, ratio: f64) -> f64 {
        (1.0 - ratio) / self.window
    }

    /// The taps of the current frame.
    #[inline]
    pub(in crate::builtin) fn taps(&self) -> Taps {
        let window = self.window;
        let mean = 1.0 + self.half as f64;
        let phases = [self.phase, (self.phase + 0.5).fract()];
        Taps {
            gains: phases.map(|tap| (PI * tap).sin().powi(2) as f32),
            delays: phases.map(|tap| (mean + (tap - 0.5) * window) as f32),
        }
    }

    /// Moves to the next frame at `speed` (from `speed`). A pending window
    /// starts when a tap passes through silence.
    #[inline]
    pub(in crate::builtin) fn advance(&mut self, speed: f64) {
        let before = self.phase;
        self.phase = (self.phase + speed).rem_euclid(1.0);
        if self.pending != self.window && crossed_silence(before, self.phase, speed) {
            self.window = self.pending;
        }
    }
}

/// Whether the phasor passed 0 or 0.5 (where one tap is silent) moving from
/// `before` to `after` at `speed`.
fn crossed_silence(before: f64, after: f64, speed: f64) -> bool {
    let half = |phase: f64| (phase * 2.0).floor();
    if speed >= 0.0 {
        half(after) != half(before) || after < before
    } else {
        half(after) != half(before) || after > before
    }
}
