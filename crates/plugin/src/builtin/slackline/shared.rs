//! What the editor thread and the audio thread share: the curves, which an
//! edit changes without a new processor, and where each envelope plays.

use std::sync::atomic::{AtomicU32, Ordering, fence};

use super::bank::{Lane, SlacklineBank};
use super::config::{MAX_POINTS, SLOT_COUNT};
use super::curve::{Curve, CurvePoint};
use crate::registry::{SlotPlay, SlotReadout};

/// One slot's points behind a sequence lock. The version is odd while the
/// editor thread writes, and a reader that sees it change tries again later,
/// so the audio thread never waits.
struct SharedCurve {
    version: AtomicU32,
    len: AtomicU32,
    points: [[AtomicU32; 3]; MAX_POINTS],
}

impl SharedCurve {
    fn new(points: &[CurvePoint]) -> Self {
        let curve = Self {
            version: AtomicU32::new(0),
            len: AtomicU32::new(0),
            points: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU32::new(0))),
        };
        curve.write(points);
        curve
    }

    /// Editor thread only: there is one writer.
    fn write(&self, points: &[CurvePoint]) {
        let version = self.version.load(Ordering::Relaxed);
        self.version
            .store(version.wrapping_add(1), Ordering::Relaxed);
        fence(Ordering::Release);
        let len = points.len().min(MAX_POINTS);
        self.len.store(len as u32, Ordering::Relaxed);
        for (cells, point) in self.points.iter().zip(points) {
            for (cell, value) in cells.iter().zip(point) {
                cell.store(value.to_bits(), Ordering::Relaxed);
            }
        }
        self.version
            .store(version.wrapping_add(2), Ordering::Release);
    }

    /// The curve and its version, or `None` in the middle of a write.
    fn read(&self) -> Option<(Curve, u32)> {
        let version = self.version.load(Ordering::Acquire);
        if version % 2 == 1 {
            return None;
        }
        let mut points: [CurvePoint; MAX_POINTS] = [[0.0; 3]; MAX_POINTS];
        let len = (self.len.load(Ordering::Relaxed) as usize).min(MAX_POINTS);
        for (point, cells) in points[..len].iter_mut().zip(&self.points) {
            *point = std::array::from_fn(|at| f32::from_bits(cells[at].load(Ordering::Relaxed)));
        }
        fence(Ordering::Acquire);
        (self.version.load(Ordering::Relaxed) == version)
            .then(|| (Curve::new(&points[..len]), version))
    }
}

/// The slot and cycle phase one envelope plays.
#[derive(Default)]
struct PlayTap {
    slot: AtomicU32,
    phase: AtomicU32,
}

/// Curves in, playheads out.
pub(super) struct Shared {
    time: Vec<SharedCurve>,
    volume: Vec<SharedCurve>,
    plays: [PlayTap; 2],
}

impl Shared {
    pub(super) fn new(bank: &SlacklineBank) -> Self {
        let curves = |lane| {
            bank.slots(lane)
                .iter()
                .map(|points| SharedCurve::new(points))
                .collect()
        };
        Self {
            time: curves(Lane::Time),
            volume: curves(Lane::Volume),
            plays: Default::default(),
        }
    }

    fn curve(&self, lane: Lane, slot: usize) -> &SharedCurve {
        let curves = match lane {
            Lane::Time => &self.time,
            Lane::Volume => &self.volume,
        };
        &curves[slot.min(SLOT_COUNT - 1)]
    }

    pub(super) fn write(&self, lane: Lane, slot: usize, points: &[CurvePoint]) {
        self.curve(lane, slot).write(points);
    }

    pub(super) fn read(&self, lane: Lane, slot: usize) -> Option<(Curve, u32)> {
        self.curve(lane, slot).read()
    }

    pub(super) fn version(&self, lane: Lane, slot: usize) -> u32 {
        self.curve(lane, slot).version.load(Ordering::Relaxed)
    }

    pub(super) fn set_play(&self, lane: Lane, slot: usize, phase: f64) {
        let tap = &self.plays[lane as usize];
        tap.slot.store(slot as u32, Ordering::Relaxed);
        tap.phase.store((phase as f32).to_bits(), Ordering::Relaxed);
    }

    pub(super) fn readout(&self) -> SlotReadout {
        let play = |lane: Lane| {
            let tap = &self.plays[lane as usize];
            SlotPlay {
                slot: tap.slot.load(Ordering::Relaxed) as usize,
                phase: f32::from_bits(tap.phase.load(Ordering::Relaxed)),
            }
        };
        SlotReadout {
            time: play(Lane::Time),
            volume: play(Lane::Volume),
        }
    }
}
