//! Delay lines for plugin delay compensation.

use crate::config::OUTPUT_CHANNELS;

type Frame = [f32; OUTPUT_CHANNELS];

/// Interleaved stereo delay lines that advance together, one block at a time.
/// Each line keeps `max_delay + max_block` frames, so a block written at the
/// current position can be read back up to `max_delay` frames late.
pub(super) struct DelayLines {
    data: Vec<f32>,
    /// Frames each line holds.
    frames: usize,
    /// Frame of each line where the current block starts.
    position: usize,
}

impl DelayLines {
    pub(super) fn new(lines: usize, max_delay: usize, max_block: usize) -> Self {
        let frames = max_delay + max_block;
        Self {
            data: vec![0.0; lines * frames * OUTPUT_CHANNELS],
            frames,
            position: 0,
        }
    }

    fn line(&self, line: usize) -> &[Frame] {
        let len = self.frames * OUTPUT_CHANNELS;
        self.data[line * len..(line + 1) * len].as_chunks().0
    }

    /// Stores an interleaved block on a line, starting at the current position.
    pub(super) fn write(&mut self, line: usize, block: &[f32]) {
        let len = self.frames * OUTPUT_CHANNELS;
        let frames = self.data[line * len..(line + 1) * len].as_chunks_mut().0;
        let (before, after) = frames.split_at_mut(self.position);
        for (slot, frame) in after
            .iter_mut()
            .chain(before.iter_mut())
            .zip(block.as_chunks::<OUTPUT_CHANNELS>().0)
        {
            *slot = *frame;
        }
    }

    /// Stores a mono block on both channels of a line.
    pub(super) fn write_mono(&mut self, line: usize, block: &[f32]) {
        let len = self.frames * OUTPUT_CHANNELS;
        let frames = self.data[line * len..(line + 1) * len].as_chunks_mut().0;
        let (before, after) = frames.split_at_mut(self.position);
        for (slot, sample) in after.iter_mut().chain(before.iter_mut()).zip(block) {
            *slot = [*sample; OUTPUT_CHANNELS];
        }
    }

    /// `frames` frames of a line, `delay` frames behind the current block.
    /// Delays longer than the line allows are shortened.
    pub(super) fn read(
        &self,
        line: usize,
        delay: usize,
        frames: usize,
    ) -> impl Iterator<Item = &Frame> {
        let delay = delay.min(self.frames.saturating_sub(frames));
        let start = (self.position + self.frames - delay) % self.frames;
        let stored = self.line(line);
        stored[start..].iter().chain(&stored[..start]).take(frames)
    }

    /// Moves every line past a block of `frames`.
    pub(super) fn advance(&mut self, frames: usize) {
        self.position = (self.position + frames) % self.frames;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_come_back_late_across_the_wrap() {
        let mut lines = DelayLines::new(2, 3, 2);
        let mut seen = Vec::new();
        for block in 0..6_u8 {
            let value = f32::from(block);
            lines.write(1, &[value, -value, value + 0.5, -value - 0.5]);
            seen.extend(lines.read(1, 3, 2).map(|frame| frame[0]));
            lines.advance(2);
        }
        // Three frames late: zeros first, then the written frames in order.
        assert_eq!(
            seen,
            [0.0, 0.0, 0.0, 0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0]
        );
    }

    #[test]
    fn a_zero_delay_reads_the_block_just_written() {
        let mut lines = DelayLines::new(1, 4, 2);
        lines.advance(5);
        lines.write(0, &[1.0, 2.0, 3.0, 4.0]);
        let frames: Vec<_> = lines.read(0, 0, 2).copied().collect();
        assert_eq!(frames, [[1.0, 2.0], [3.0, 4.0]]);
    }
}
