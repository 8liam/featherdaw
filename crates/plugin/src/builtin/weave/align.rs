//! Delays that line up parallel paths, and gains that move without clicks.

use super::config::{MAX_ALIGN_FRAMES, RAMP_SECONDS};
use crate::config::CHANNELS;

/// A stereo delay of a whole number of frames. Its memory is allocated once,
/// and it only touches as many frames as it delays.
#[derive(Debug, Default)]
pub(super) struct Align {
    buffer: Vec<[f32; CHANNELS]>,
    delay: usize,
    at: usize,
}

impl Align {
    pub(super) fn new() -> Self {
        Self {
            buffer: vec![[0.0; CHANNELS]; MAX_ALIGN_FRAMES],
            delay: 0,
            at: 0,
        }
    }

    /// Sets the delay. A new one starts from silence.
    pub(super) fn set(&mut self, delay: usize) {
        let delay = delay.min(self.buffer.len());
        if delay != self.delay {
            self.delay = delay;
            self.clear();
        }
    }

    pub(super) fn clear(&mut self) {
        self.at = 0;
        self.buffer[..self.delay].fill([0.0; CHANNELS]);
    }

    /// Takes a frame and gives the one from `delay` frames ago.
    #[inline]
    pub(super) fn tick(&mut self, frame: [f32; CHANNELS]) -> [f32; CHANNELS] {
        if self.delay == 0 {
            return frame;
        }
        let late = std::mem::replace(&mut self.buffer[self.at], frame);
        self.at += 1;
        if self.at == self.delay {
            self.at = 0;
        }
        late
    }
}

/// A gain that glides to its target.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ramp {
    now: f32,
    target: f32,
    step: f32,
}

impl Ramp {
    pub(super) fn new(value: f32) -> Self {
        Self {
            now: value,
            target: value,
            step: 1.0,
        }
    }

    pub(super) fn set_rate(&mut self, sample_rate: u32) {
        self.step = (1.0 / (RAMP_SECONDS * f64::from(sample_rate.max(1)))) as f32;
    }

    pub(super) fn set(&mut self, target: f32) {
        self.target = target;
    }

    /// Jumps to the target, before anything played.
    pub(super) fn snap(&mut self) {
        self.now = self.target;
    }

    /// Fades in from silence.
    pub(super) fn mute(&mut self) {
        self.now = 0.0;
    }

    /// Carries on from where `other` is.
    pub(super) fn follow(&mut self, other: &Self) {
        self.now = other.now;
    }

    pub(super) fn is_silent(&self) -> bool {
        self.now == 0.0 && self.target == 0.0
    }

    #[inline]
    pub(super) fn tick(&mut self) -> f32 {
        if self.now != self.target {
            self.now += (self.target - self.now).clamp(-self.step, self.step);
        }
        self.now
    }
}
