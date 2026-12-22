//! A mono delay line with integer and fractional reads.

/// A ring buffer allocated in `prepare`.
#[derive(Debug, Clone, Default)]
pub(in crate::builtin) struct DelayLine {
    buffer: Vec<f32>,
    write: usize,
}

impl DelayLine {
    /// Holds `frames` of history. Allocates.
    pub(in crate::builtin) fn allocate(&mut self, frames: usize) {
        self.buffer = vec![0.0; frames.max(2)];
        self.write = 0;
    }

    pub(in crate::builtin) fn clear(&mut self) {
        self.buffer.fill(0.0);
    }

    /// Every sample held, for tests that check the state settles.
    #[cfg(test)]
    pub(in crate::builtin) fn samples(&self) -> &[f32] {
        &self.buffer
    }

    /// Longest delay that can be read, in frames.
    pub(in crate::builtin) fn capacity(&self) -> usize {
        self.buffer.len().saturating_sub(1)
    }

    /// Pushes a sample. Do this after the reads of the same frame.
    #[inline]
    pub(in crate::builtin) fn push(&mut self, sample: f32) {
        if self.buffer.is_empty() {
            return;
        }
        self.buffer[self.write] = sample;
        // A compare instead of `%`: this runs per sample, and division is slow.
        self.write += 1;
        if self.write == self.buffer.len() {
            self.write = 0;
        }
    }

    /// The sample pushed `delay` frames ago (1 is the last one pushed).
    #[inline]
    pub(in crate::builtin) fn read(&self, delay: usize) -> f32 {
        let length = self.buffer.len();
        if length == 0 {
            return 0.0;
        }
        let delay = delay.clamp(1, length);
        // `write < length` and `delay >= 1`, so one subtraction wraps it.
        let index = self.write + length - delay;
        self.buffer[if index >= length {
            index - length
        } else {
            index
        }]
    }

    /// Linear interpolation between two frames.
    #[inline]
    pub(in crate::builtin) fn read_frac(&self, delay: f32) -> f32 {
        let delay = delay.clamp(1.0, self.capacity() as f32);
        let whole = delay as usize;
        let frac = delay - whole as f32;
        let near = self.read(whole);
        let far = self.read(whole + 1);
        near + (far - near) * frac
    }
}
