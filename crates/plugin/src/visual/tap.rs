//! The tap: a ring of the last frames and the meter levels, all atomics.

use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use super::config::TAP_FRAMES;

const MASK: usize = TAP_FRAMES - 1;

/// Peak and RMS of each channel, linear.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Levels {
    /// Decaying peak, left then right.
    pub peak: [f32; 2],
    /// Smoothed RMS, left then right.
    pub rms: [f32; 2],
}

/// Shared by a visualizer's processor (the only writer, on the audio
/// thread) and its controller (readers on the UI thread). Writing never
/// allocates, locks or blocks; a reader may see a frame torn between two
/// blocks, which only matters for a display.
#[derive(Debug)]
pub struct VisualTap {
    left: Box<[AtomicU32]>,
    right: Box<[AtomicU32]>,
    /// Frames written since creation; the next write goes at `head & MASK`.
    head: AtomicUsize,
    peak: [AtomicU32; 2],
    rms: [AtomicU32; 2],
    sample_rate: AtomicU32,
}

fn ring() -> Box<[AtomicU32]> {
    (0..TAP_FRAMES).map(|_| AtomicU32::new(0)).collect()
}

impl Default for VisualTap {
    fn default() -> Self {
        Self {
            left: ring(),
            right: ring(),
            head: AtomicUsize::new(0),
            peak: [AtomicU32::new(0), AtomicU32::new(0)],
            rms: [AtomicU32::new(0), AtomicU32::new(0)],
            sample_rate: AtomicU32::new(0),
        }
    }
}

impl VisualTap {
    /// Records the rate the processor runs at.
    pub fn set_sample_rate(&self, rate: u32) {
        self.sample_rate.store(rate, Ordering::Relaxed);
    }

    /// The rate the processor runs at; 0 before it is prepared.
    pub fn sample_rate(&self) -> u32 {
        self.sample_rate.load(Ordering::Relaxed)
    }

    /// Appends equally long channels. Audio thread only.
    pub fn write(&self, left: &[f32], right: &[f32]) {
        let mut head = self.head.load(Ordering::Relaxed);
        for (l, r) in left.iter().zip(right) {
            let index = head & MASK;
            if let (Some(a), Some(b)) = (self.left.get(index), self.right.get(index)) {
                a.store(l.to_bits(), Ordering::Relaxed);
                b.store(r.to_bits(), Ordering::Relaxed);
            }
            head = head.wrapping_add(1);
        }
        self.head.store(head, Ordering::Release);
    }

    /// Publishes meter levels. Audio thread only.
    pub fn set_levels(&self, levels: Levels) {
        for channel in 0..2 {
            self.peak[channel].store(levels.peak[channel].to_bits(), Ordering::Relaxed);
            self.rms[channel].store(levels.rms[channel].to_bits(), Ordering::Relaxed);
        }
    }

    /// The latest meter levels.
    pub fn levels(&self) -> Levels {
        let read = |slot: &AtomicU32| f32::from_bits(slot.load(Ordering::Relaxed));
        Levels {
            peak: [read(&self.peak[0]), read(&self.peak[1])],
            rms: [read(&self.rms[0]), read(&self.rms[1])],
        }
    }

    /// Frames written so far, to tell whether new audio arrived.
    pub fn frames_written(&self) -> usize {
        self.head.load(Ordering::Acquire)
    }

    /// Copies the last `frames` frames (at most `TAP_FRAMES`, fewer before
    /// that many were written) into `left` and `right`, oldest first.
    pub fn snapshot(&self, frames: usize, left: &mut Vec<f32>, right: &mut Vec<f32>) {
        let head = self.head.load(Ordering::Acquire);
        let count = frames.min(TAP_FRAMES).min(head);
        left.clear();
        right.clear();
        let read = |ring: &[AtomicU32], index: usize| {
            ring.get(index & MASK)
                .map_or(0.0, |slot| f32::from_bits(slot.load(Ordering::Relaxed)))
        };
        for offset in 0..count {
            let index = head.wrapping_sub(count).wrapping_add(offset);
            left.push(read(&self.left, index));
            right.push(read(&self.right, index));
        }
    }
}
