//! A sine low-frequency oscillator.

use std::f32::consts::TAU;

/// Phase in cycles, 0.0 to 1.0.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::builtin) struct Lfo {
    phase: f32,
}

impl Lfo {
    pub(in crate::builtin) fn reset(&mut self) {
        self.phase = 0.0;
    }

    /// Moves on by `increment` cycles (rate over sample rate).
    #[inline]
    pub(in crate::builtin) fn advance(&mut self, increment: f32) {
        self.phase += increment;
        self.phase -= self.phase.floor();
    }

    /// Sine at the current phase plus `offset` cycles, -1.0 to 1.0.
    #[inline]
    pub(in crate::builtin) fn sine(&self, offset: f32) -> f32 {
        ((self.phase + offset) * TAU).sin()
    }
}
