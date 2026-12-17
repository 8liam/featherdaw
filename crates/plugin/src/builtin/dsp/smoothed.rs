//! A parameter that ramps to new values instead of jumping, so knob moves and
//! automation do not click. Allocation free.

use super::config::{PARAM_SMOOTHING_SECONDS, SMOOTHING_BLOCK};

/// A value that moves linearly to its target over a fixed number of frames.
///
/// Values set before the first block (saved values applied after `create`)
/// should be made current with `snap` in `prepare`, so a new instance does
/// not sweep from its defaults.
#[derive(Debug, Clone, Copy)]
pub(in crate::builtin) struct SmoothedParam {
    current: f32,
    target: f32,
    step: f32,
    remaining: u32,
    ramp: u32,
}

impl SmoothedParam {
    /// A parameter resting at `value`. The ramp is one frame until `set_rate`.
    pub(in crate::builtin) const fn new(value: f32) -> Self {
        Self {
            current: value,
            target: value,
            step: 0.0,
            remaining: 0,
            ramp: 1,
        }
    }

    /// Sets the ramp length for `sample_rate`.
    pub(in crate::builtin) fn set_rate(&mut self, sample_rate: f64) {
        self.set_ramp(sample_rate, PARAM_SMOOTHING_SECONDS);
    }

    /// Sets a ramp of `seconds` for `sample_rate`, for values that need a
    /// slower glide than the default.
    pub(in crate::builtin) fn set_ramp(&mut self, sample_rate: f64, seconds: f64) {
        self.ramp = ((sample_rate * seconds).round() as u32).max(1);
    }

    /// Starts a ramp to `target`. Repeating the target changes nothing.
    pub(in crate::builtin) fn set(&mut self, target: f32) {
        if target == self.target {
            return;
        }
        self.target = target;
        self.remaining = self.ramp;
        self.step = (target - self.current) / self.ramp as f32;
    }

    /// Jumps to the target.
    pub(in crate::builtin) fn snap(&mut self) {
        self.current = self.target;
        self.remaining = 0;
    }

    /// The value `frame` frames into the current block, without advancing.
    #[inline]
    pub(in crate::builtin) fn peek(&self, frame: usize) -> f32 {
        let ahead = frame as u64 + 1;
        if ahead < u64::from(self.remaining) {
            self.current + self.step * ahead as f32
        } else {
            self.target
        }
    }

    /// Moves `frames` along the ramp.
    #[inline]
    pub(in crate::builtin) fn advance(&mut self, frames: usize) {
        let frames = u32::try_from(frames).unwrap_or(u32::MAX);
        if frames >= self.remaining {
            self.current = self.target;
            self.remaining = 0;
        } else {
            self.current += self.step * frames as f32;
            self.remaining -= frames;
        }
    }

    /// The value of the next frame, advancing by one.
    #[cfg(test)]
    fn next(&mut self) -> f32 {
        let value = self.peek(0);
        self.advance(1);
        value
    }

    /// The value now.
    pub(in crate::builtin) fn current(&self) -> f32 {
        self.current
    }

    /// Whether a ramp is running.
    pub(in crate::builtin) fn is_ramping(&self) -> bool {
        self.remaining > 0
    }
}

/// Frames to render before coefficients that follow a ramp are recomputed.
pub(in crate::builtin) fn control_block(frames: usize, ramping: bool) -> usize {
    if ramping {
        frames.min(SMOOTHING_BLOCK)
    } else {
        frames
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramps_linearly_and_peek_matches_next() {
        let mut value = SmoothedParam::new(0.0);
        value.ramp = 4;
        value.set(1.0);
        let peeked: Vec<f32> = (0..6).map(|frame| value.peek(frame)).collect();
        let walked: Vec<f32> = (0..6).map(|_| value.next()).collect();
        assert_eq!(peeked, [0.25, 0.5, 0.75, 1.0, 1.0, 1.0]);
        assert_eq!(walked, peeked);
        assert!(!value.is_ramping());
    }

    #[test]
    fn a_new_target_mid_ramp_starts_from_where_it_is() {
        let mut value = SmoothedParam::new(0.0);
        value.ramp = 4;
        value.set(1.0);
        value.advance(2);
        value.set(0.0);
        assert_eq!(value.next(), 0.375);
        value.advance(10);
        assert_eq!(value.current(), 0.0);
        value.set(2.0);
        value.snap();
        assert_eq!(value.current(), 2.0);
    }
}
