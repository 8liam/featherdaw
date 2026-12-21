//! A stereo lookahead brickwall limiter for the end of a mastering chain.
//!
//! The gain each frame needs to stay under the ceiling goes through a sliding
//! minimum over one lookahead, a release ramp and a moving average over one
//! lookahead, while the audio is delayed by the same lookahead. A final clamp
//! makes the ceiling exact.

use crate::builtin::dsp::{DelayLine, lin_to_db};
use crate::config::CHANNELS;

/// A sliding minimum over a span of frames, in a fixed ring.
#[derive(Default)]
struct SlidingMin {
    entries: Vec<(u64, f32)>,
    head: usize,
    len: usize,
}

impl SlidingMin {
    fn allocate(&mut self, capacity: usize) {
        self.entries = vec![(0, 1.0); capacity.max(2)];
        self.clear();
    }

    fn clear(&mut self) {
        self.head = 0;
        self.len = 0;
    }

    /// Pushes `value` at `time` and returns the minimum since `time - span`.
    fn push(&mut self, time: u64, value: f32, span: u64) -> f32 {
        let capacity = self.entries.len();
        while self.len > 0 {
            let back = (self.head + self.len - 1) % capacity;
            if self.entries[back].1 >= value {
                self.len -= 1;
            } else {
                break;
            }
        }
        while self.len > 0 && time - self.entries[self.head].0 > span {
            self.head = (self.head + 1) % capacity;
            self.len -= 1;
        }
        if self.len == capacity {
            self.head = (self.head + 1) % capacity;
            self.len -= 1;
        }
        let slot = (self.head + self.len) % capacity;
        self.entries[slot] = (time, value);
        self.len += 1;
        self.entries[self.head].1
    }
}

/// Allocate with `allocate` in `prepare`; everything else is allocation free.
#[derive(Default)]
pub(in crate::builtin) struct PeakLimiter {
    ceiling: f32,
    release: f32,
    /// Lookahead in frames, at least 1 once allocated.
    lookahead: usize,
    time: u64,
    lines: [DelayLine; CHANNELS],
    minimum: SlidingMin,
    released: f32,
    average: Vec<f32>,
    average_at: usize,
    average_sum: f64,
    /// Most gain taken off since the meter last read it, as `1 - gain`.
    deepest: f32,
}

impl PeakLimiter {
    /// Room for lookaheads up to `max_frames`. Allocates and clears.
    pub(in crate::builtin) fn allocate(&mut self, max_frames: usize) {
        let frames = max_frames.max(1) + 2;
        self.lines.iter_mut().for_each(|line| line.allocate(frames));
        self.minimum.allocate(frames);
        self.average = vec![1.0; frames];
        self.lookahead = self.lookahead.clamp(1, frames - 2);
        self.reset();
    }

    /// Linear ceiling.
    pub(in crate::builtin) fn set_ceiling(&mut self, ceiling: f32) {
        self.ceiling = ceiling;
    }

    /// Release coefficient per frame, from `time_coef`.
    pub(in crate::builtin) fn set_release(&mut self, coef: f32) {
        self.release = coef;
    }

    /// Lookahead in frames, limited to the allocated room.
    pub(in crate::builtin) fn set_lookahead(&mut self, frames: usize) {
        let room = self.average.len().saturating_sub(2).max(1);
        let frames = frames.clamp(1, room);
        if frames != self.lookahead {
            self.lookahead = frames;
            self.clear_gain();
        }
    }

    /// Frames of delay.
    pub(in crate::builtin) fn latency(&self) -> usize {
        self.lookahead
    }

    pub(in crate::builtin) fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.clear_gain();
    }

    fn clear_gain(&mut self) {
        self.minimum.clear();
        self.released = 1.0;
        self.average.fill(1.0);
        self.average_sum = self.lookahead as f64;
    }

    /// The most gain reduction since the last call, in dB, for a meter.
    pub(in crate::builtin) fn take_reduction_db(&mut self) -> f32 {
        let gain = 1.0 - std::mem::take(&mut self.deepest);
        -lin_to_db(gain).min(0.0)
    }

    /// Limits one stereo frame. Before `allocate` it passes audio through.
    #[inline]
    pub(in crate::builtin) fn process(&mut self, frame: [f32; CHANNELS]) -> [f32; CHANNELS] {
        let ring = self.average.len();
        if ring == 0 {
            return frame;
        }
        let loudest = frame.iter().fold(0.0_f32, |peak, s| peak.max(s.abs()));
        let needed = if loudest > self.ceiling {
            self.ceiling / loudest
        } else {
            1.0
        };
        let lowest = self.minimum.push(self.time, needed, self.lookahead as u64);
        self.time += 1;
        self.released = if lowest < self.released {
            lowest
        } else {
            lowest + (self.released - lowest) * self.release
        };
        let oldest = self.average[(self.average_at + ring - self.lookahead) % ring];
        self.average_sum += f64::from(self.released) - f64::from(oldest);
        self.average[self.average_at] = self.released;
        self.average_at = (self.average_at + 1) % ring;
        let gain = ((self.average_sum / self.lookahead as f64) as f32).min(1.0);
        self.deepest = self.deepest.max(1.0 - gain);
        let mut out = [0.0; CHANNELS];
        for (channel, sample) in frame.into_iter().enumerate() {
            self.lines[channel].push(sample);
            let delayed = self.lines[channel].read(self.lookahead + 1);
            out[channel] = (delayed * gain).clamp(-self.ceiling, self.ceiling);
        }
        out
    }
}
