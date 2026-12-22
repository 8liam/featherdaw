//! The record buffer the time envelope reads back.

use crate::config::CHANNELS;

/// Frames a read needs past its delay, for the interpolation.
const GUARD: usize = 3;

/// A stereo ring buffer. It counts the frames recorded since the last clear,
/// so clearing 24 seconds of audio costs nothing on the audio thread.
#[derive(Debug, Default)]
pub(super) struct History {
    frames: Vec<[f32; CHANNELS]>,
    write: usize,
    recorded: usize,
}

impl History {
    /// Holds `frames` of history. Allocates.
    pub(super) fn allocate(&mut self, frames: usize) {
        self.frames = vec![[0.0; CHANNELS]; frames + GUARD];
        self.clear();
    }

    pub(super) fn clear(&mut self) {
        self.write = 0;
        self.recorded = 0;
    }

    /// Longest delay that can be read, in frames.
    pub(super) fn window(&self) -> usize {
        self.frames.len().saturating_sub(GUARD)
    }

    #[inline]
    pub(super) fn push(&mut self, frame: [f32; CHANNELS]) {
        self.frames[self.write] = frame;
        self.write += 1;
        if self.write == self.frames.len() {
            self.write = 0;
        }
        self.recorded = (self.recorded + 1).min(self.frames.len());
    }

    /// The frame pushed `delay` pushes before the newest, or silence from
    /// before the recording started.
    #[inline]
    fn at(&self, delay: usize) -> [f32; CHANNELS] {
        if delay >= self.recorded {
            return [0.0; CHANNELS];
        }
        // `write < len` and `delay < len`, so one wrap is enough.
        let index = self.write + self.frames.len() - 1 - delay;
        self.frames[if index >= self.frames.len() {
            index - self.frames.len()
        } else {
            index
        }]
    }

    /// The signal `delay` frames before the newest one. A whole delay reads
    /// its frame exactly; between frames it is a cubic through four of them,
    /// which keeps the highs of a slowed-down signal.
    #[inline]
    pub(super) fn read(&self, delay: f64) -> [f32; CHANNELS] {
        let whole = delay as usize;
        let t = (delay - whole as f64) as f32;
        let near = self.at(whole);
        if t <= 0.0 {
            return near;
        }
        let newer = self.at(whole.saturating_sub(1));
        let (far, older) = (self.at(whole + 1), self.at(whole + 2));
        std::array::from_fn(|channel| {
            let (a, b, c, d) = (newer[channel], near[channel], far[channel], older[channel]);
            let slope = 0.5 * (c - a);
            let curve = a - 2.5 * b + 2.0 * c - 0.5 * d;
            let twist = 0.5 * (d - a) + 1.5 * (b - c);
            ((twist * t + curve) * t + slope) * t + b
        })
    }
}
