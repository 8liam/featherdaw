//! What the processor shares with its editor: the spectra before and after
//! the EQ and the dynamic gain of every band. All atomics; the audio thread
//! never locks or allocates for it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use super::config::BANDS;
use crate::builtin::dsp::SpectrumTap;
use crate::registry::EqualizerReadout;

pub(super) struct Meters {
    pub(super) before: Arc<SpectrumTap>,
    pub(super) after: Arc<SpectrumTap>,
    /// Dynamic gain per band in dB, as `f32` bits.
    gains: [AtomicU32; BANDS],
    /// Sample rate as `f32` bits.
    rate: AtomicU32,
}

impl Meters {
    pub(super) fn new() -> Arc<Self> {
        Arc::new(Self {
            before: SpectrumTap::new(),
            after: SpectrumTap::new(),
            gains: std::array::from_fn(|_| AtomicU32::new(0)),
            rate: AtomicU32::new(0),
        })
    }

    pub(super) fn set_rate(&self, rate: f64) {
        self.before.set_rate(rate);
        self.after.set_rate(rate);
        self.rate.store((rate as f32).to_bits(), Ordering::Relaxed);
    }

    pub(super) fn set_gain(&self, band: usize, gain_db: f32) {
        self.gains[band].store(gain_db.to_bits(), Ordering::Relaxed);
    }

    /// UI thread; allocates.
    pub(super) fn read(&self) -> EqualizerReadout {
        EqualizerReadout {
            before: self.before.spectrum(),
            after: self.after.spectrum(),
            band_gains: self
                .gains
                .iter()
                .map(|gain| f32::from_bits(gain.load(Ordering::Relaxed)))
                .collect(),
            sample_rate: f32::from_bits(self.rate.load(Ordering::Relaxed)),
        }
    }
}
