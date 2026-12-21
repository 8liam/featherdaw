//! A lock-free tap from the audio thread to an editor's gain meters. The
//! audio thread stores the latest meter values and cycle position as `f32`
//! bits in atomics; the UI thread reads whatever is newest. A torn read only
//! shows one meter a block late, so no lock is needed.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::config::MAX_GAIN_METERS;

/// Shared between a processor (writer) and its controller (reader).
pub(in crate::builtin) struct GainTap {
    meters: [AtomicU32; MAX_GAIN_METERS],
    /// Cycle position 0 to 1, or a negative number for none.
    cycle: AtomicU32,
}

/// Stored cycle position meaning "nothing plays".
const NO_CYCLE: f32 = -1.0;

impl GainTap {
    pub(in crate::builtin) fn new() -> Arc<Self> {
        Arc::new(Self {
            meters: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
            cycle: AtomicU32::new(NO_CYCLE.to_bits()),
        })
    }

    /// Stores meter `index` in dB. Audio thread; out-of-range indexes are
    /// ignored.
    #[inline]
    pub(in crate::builtin) fn set_meter(&self, index: usize, db: f32) {
        if let Some(meter) = self.meters.get(index) {
            meter.store(db.to_bits(), Ordering::Relaxed);
        }
    }

    /// Stores the playhead position in the drawn cycle, or `None`.
    #[inline]
    pub(in crate::builtin) fn set_cycle(&self, cycle: Option<f32>) {
        let stored = cycle.map_or(NO_CYCLE, |phase| phase.clamp(0.0, 1.0));
        self.cycle.store(stored.to_bits(), Ordering::Relaxed);
    }

    /// Meter `index` in dB.
    pub(in crate::builtin) fn meter(&self, index: usize) -> f32 {
        self.meters
            .get(index)
            .map_or(0.0, |meter| f32::from_bits(meter.load(Ordering::Relaxed)))
    }

    /// The playhead position, if one is playing.
    pub(in crate::builtin) fn cycle(&self) -> Option<f32> {
        let cycle = f32::from_bits(self.cycle.load(Ordering::Relaxed));
        (cycle >= 0.0).then_some(cycle)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_round_trip_and_extra_meters_are_ignored() {
        let tap = GainTap::new();
        assert_eq!(tap.cycle(), None);
        assert_eq!(tap.meter(0), 0.0);
        tap.set_meter(1, -6.5);
        tap.set_meter(MAX_GAIN_METERS, -3.0);
        tap.set_cycle(Some(0.25));
        assert_eq!(tap.meter(1), -6.5);
        assert_eq!(tap.meter(MAX_GAIN_METERS), 0.0);
        assert_eq!(tap.cycle(), Some(0.25));
        tap.set_cycle(None);
        assert_eq!(tap.cycle(), None);
    }
}
