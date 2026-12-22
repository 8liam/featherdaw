//! Reads one region of a sample forwards or backwards, once.

use super::super::sampler::sample::Sample;
use crate::config::CHANNELS;

/// Position inside `first..end` of a sample, with a cut fade.
#[derive(Default)]
pub(in crate::builtin) struct Playhead {
    position: f64,
    first: usize,
    end: usize,
    step: f64,
    /// 1 while playing; falls to 0 once the voice is cut.
    fade: f64,
    fade_step: f64,
}

impl Playhead {
    /// Starts at the region's first frame, or its last when `step` is negative.
    pub(in crate::builtin) fn start(first: usize, end: usize, step: f64) -> Self {
        let position = if step < 0.0 {
            end.saturating_sub(1) as f64
        } else {
            first as f64
        };
        Self {
            position,
            first,
            end,
            step,
            fade: 1.0,
            fade_step: 0.0,
        }
    }

    /// Fades the voice out over `frames` output frames.
    pub(in crate::builtin) fn cut(&mut self, frames: f64) {
        if self.fade_step == 0.0 {
            self.fade_step = 1.0 / frames.max(1.0);
        }
    }

    /// Output frames left before the region ends, counting the next one.
    pub(in crate::builtin) fn remaining(&self, sample: &Sample) -> f64 {
        let end = self.end.min(sample.frames.len()) as f64;
        let left = if self.step < 0.0 {
            self.position - self.first as f64 + 1.0
        } else {
            end - self.position
        };
        left / self.step.abs()
    }

    /// The next frame, or `None` once the region or the cut fade has ended.
    pub(in crate::builtin) fn read(&mut self, sample: &Sample) -> Option<[f64; CHANNELS]> {
        let end = self.end.min(sample.frames.len());
        if self.fade <= 0.0 || self.position < self.first as f64 || self.position >= end as f64 {
            return None;
        }
        let index = self.position as usize;
        let fraction = self.position.fract();
        let next = (index + 1).min(end - 1);
        let gain = self.fade;
        self.position += self.step;
        self.fade -= self.fade_step;
        Some(std::array::from_fn(|ch| {
            let a = f64::from(sample.frames[index][ch]);
            let b = f64::from(sample.frames[next][ch]);
            (a + (b - a) * fraction) * gain
        }))
    }
}
