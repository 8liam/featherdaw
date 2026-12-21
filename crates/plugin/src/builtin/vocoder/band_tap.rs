//! A lock-free tap from the audio thread to the editor's band meters. The
//! audio thread stores each band's centre and level as `f32` bits once per
//! block; the UI thread reads the newest values. A torn read only shows one
//! band a block late, so no lock is needed.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use super::config::{BAND_METER_FLOOR_DB, BAND_METER_SILENCE, MAX_BANDS};
use crate::builtin::dsp::lin_to_db;
use crate::layout::{CurvePoints, response_x};

/// Shared between the vocoder (writer) and its controller (reader).
pub(super) struct BandTap {
    centres: [AtomicU32; MAX_BANDS],
    levels: [AtomicU32; MAX_BANDS],
    count: AtomicUsize,
}

impl BandTap {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            centres: std::array::from_fn(|_| AtomicU32::new(0)),
            levels: std::array::from_fn(|_| AtomicU32::new(0)),
            count: AtomicUsize::new(0),
        })
    }

    /// Stores how many bands play. Audio thread.
    #[inline]
    pub(super) fn set_count(&self, count: usize) {
        self.count.store(count.min(MAX_BANDS), Ordering::Relaxed);
    }

    /// Stores band `index`'s centre in hertz and its level, linear. Audio
    /// thread; out-of-range indexes are ignored.
    #[inline]
    pub(super) fn set_band(&self, index: usize, centre: f32, level: f32) {
        if let (Some(at), Some(heard)) = (self.centres.get(index), self.levels.get(index)) {
            at.store(centre.to_bits(), Ordering::Relaxed);
            heard.store(level.to_bits(), Ordering::Relaxed);
        }
    }

    /// Each band's level in dB, lowest band first.
    pub(super) fn levels_db(&self) -> Vec<f32> {
        let count = self.count.load(Ordering::Relaxed);
        self.levels
            .iter()
            .take(count)
            .map(|level| {
                lin_to_db(f32::from_bits(level.load(Ordering::Relaxed)).max(BAND_METER_SILENCE))
            })
            .collect()
    }

    /// The band levels as bars for the editor's analyzer backdrop: `x` is
    /// log frequency and `y` the level from the floor (0) to 0 dB (1). Each
    /// bar spans halfway to its neighbours. UI thread; allocates.
    pub(super) fn bars(&self) -> CurvePoints {
        let count = self.count.load(Ordering::Relaxed);
        let centres: Vec<f64> = self
            .centres
            .iter()
            .take(count)
            .map(|centre| response_x(f64::from(f32::from_bits(centre.load(Ordering::Relaxed)))))
            .collect();
        let levels = self.levels_db();
        let mut points = CurvePoints::with_capacity(count * 4);
        for (index, (&x, &db)) in centres.iter().zip(&levels).enumerate() {
            let next = centres.get(index + 1).map(|after| after - x);
            let previous = index.checked_sub(1).map(|at| x - centres[at]);
            let below = previous.or(next).unwrap_or(0.0) / 2.0;
            let above = next.or(previous).unwrap_or(0.0) / 2.0;
            let (left, right) = ((x - below).max(0.0) as f32, (x + above).min(1.0) as f32);
            let y = (1.0 - db / BAND_METER_FLOOR_DB).clamp(0.0, 1.0);
            points.extend([[left, 0.0], [left, y], [right, y], [right, 0.0]]);
        }
        points
    }
}
