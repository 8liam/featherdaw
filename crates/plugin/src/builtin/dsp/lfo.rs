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

    /// Sine and cosine at the current phase. With [`phase_offset`], gives
    /// the sine at many fixed offsets for one `sin_cos` per frame.
    #[inline]
    pub(in crate::builtin) fn sin_cos(&self) -> (f32, f32) {
        (self.phase * TAU).sin_cos()
    }
}

/// Cosine and sine of `offset` cycles, to shift a [`Lfo::sin_cos`] pair by.
pub(in crate::builtin) fn phase_offset(offset: f32) -> PhaseOffset {
    let (sin, cos) = (offset * TAU).sin_cos();
    PhaseOffset { cos, sin }
}

/// A fixed phase shift, applied by angle addition.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::builtin) struct PhaseOffset {
    cos: f32,
    sin: f32,
}

impl PhaseOffset {
    /// The sine at `offset` past a phase whose sine and cosine are given.
    #[inline]
    pub(in crate::builtin) fn sine(self, (sin, cos): (f32, f32)) -> f32 {
        sin * self.cos + cos * self.sin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shifted_pair_matches_the_direct_sine() {
        let mut lfo = Lfo::default();
        for step in 0..1_000 {
            for offset in [0.0, 0.0625, 0.3, 0.5, 0.9375] {
                let direct = lfo.sine(offset);
                let shifted = phase_offset(offset).sine(lfo.sin_cos());
                assert!((direct - shifted).abs() < 2.0e-6, "{step} {offset}");
            }
            lfo.advance(0.0137);
        }
    }
}
