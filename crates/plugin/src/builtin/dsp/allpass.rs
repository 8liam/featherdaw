//! A Schroeder all-pass on a delay line, read at a fractional delay so a
//! reverb tank can swing it.

use super::delay_line::DelayLine;
use super::util::flush_denormal;

/// Extra frames past the longest delay, for the interpolation.
const ROOM: usize = 2;

#[derive(Debug, Clone, Default)]
pub(in crate::builtin) struct Allpass {
    line: DelayLine,
}

impl Allpass {
    /// Holds delays up to `frames`. Allocates.
    pub(in crate::builtin) fn allocate(&mut self, frames: usize) {
        self.line.allocate(frames + ROOM);
    }

    pub(in crate::builtin) fn clear(&mut self) {
        self.line.clear();
    }

    /// Every sample held, for tests that check the state settles.
    #[cfg(test)]
    pub(in crate::builtin) fn samples(&self) -> &[f32] {
        self.line.samples()
    }

    /// One frame through `(-gain + z^-delay) / (1 - gain z^-delay)`: flat
    /// in magnitude for any gain below one.
    #[inline]
    pub(in crate::builtin) fn process(&mut self, input: f32, gain: f32, delay: f32) -> f32 {
        let delayed = self.line.read_frac(delay);
        let stored = flush_denormal(input + delayed * gain);
        self.line.push(stored);
        delayed - stored * gain
    }

    /// [`Allpass::process`] at a whole number of frames, which skips the
    /// interpolation. It gives the same samples, bar the sign of a zero.
    #[inline]
    pub(in crate::builtin) fn process_at(&mut self, input: f32, gain: f32, delay: usize) -> f32 {
        let delayed = self.line.read(delay);
        let stored = flush_denormal(input + delayed * gain);
        self.line.push(stored);
        delayed - stored * gain
    }

    /// The inner line `delay` frames back, for output taps.
    #[inline]
    pub(in crate::builtin) fn tap(&self, delay: usize) -> f32 {
        self.line.read(delay)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_all_pass_keeps_the_energy_of_an_impulse() {
        let mut allpass = Allpass::default();
        allpass.allocate(37);
        let energy: f32 = (0..20_000)
            .map(|frame| {
                let input = if frame == 0 { 1.0 } else { 0.0 };
                allpass.process(input, 0.7, 37.0).powi(2)
            })
            .sum();
        assert!((energy - 1.0).abs() < 1.0e-3, "{energy}");
    }

    #[test]
    fn a_whole_delay_matches_the_interpolated_read() {
        let (mut whole, mut read) = (Allpass::default(), Allpass::default());
        whole.allocate(37);
        read.allocate(37);
        for frame in 0..2_000 {
            let input = ((frame * 7919) % 101) as f32 / 50.0 - 1.0;
            let a = whole.process_at(input, 0.6, 37);
            let b = read.process(input, 0.6, 37.0);
            assert_eq!(a + 0.0, b + 0.0, "{frame}");
        }
    }
}
