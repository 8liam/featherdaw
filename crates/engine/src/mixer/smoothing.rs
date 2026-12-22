//! Linear ramps for volume and pan.

use crate::config::PARAM_SMOOTHING_SECONDS;

/// Frames a parameter change takes at `sample_rate`.
pub(crate) fn ramp_frames(sample_rate: u32) -> u32 {
    ((f64::from(sample_rate) * PARAM_SMOOTHING_SECONDS).round() as u32).max(1)
}

/// A gain that moves to its target over a fixed number of frames.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Smoothed {
    current: f32,
    target: f32,
    step: f32,
    remaining: u32,
}

impl Smoothed {
    /// Jumps to `value`.
    pub(crate) fn snap(&mut self, value: f32) {
        *self = Self {
            current: value,
            target: value,
            step: 0.0,
            remaining: 0,
        };
    }

    /// Starts a ramp to `target`. Repeating the current target changes nothing.
    pub(crate) fn set_target(&mut self, target: f32, frames: u32) {
        if target == self.target {
            return;
        }
        self.target = target;
        self.step = (target - self.current) / frames as f32;
        self.remaining = frames;
    }

    /// Whether it rests at 0.0 with no ramp under way.
    pub(crate) fn is_silent(&self) -> bool {
        self.remaining == 0 && self.current == 0.0
    }

    /// The value for the next frame.
    #[inline]
    pub(crate) fn tick(&mut self) -> f32 {
        if self.remaining > 0 {
            self.remaining -= 1;
            self.current = if self.remaining == 0 {
                self.target
            } else {
                self.current + self.step
            };
        }
        self.current
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reaches_the_target_after_the_ramp() {
        let mut value = Smoothed::default();
        value.snap(0.0);
        value.set_target(1.0, 4);
        let ramp: Vec<f32> = (0..5).map(|_| value.tick()).collect();
        assert_eq!(ramp, [0.25, 0.5, 0.75, 1.0, 1.0]);
    }
}
