//! Live effect meters: input and output peaks, gain reduction and the
//! stereo picture, in atomics the audio thread writes and the UI reads.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use super::config::{
    METER_FALL_SECONDS, REDUCTION_FALL_DB_PER_SECOND, STEREO_ENERGY_FLOOR, STEREO_SETTLE_SECONDS,
};

/// What an effect's meters show now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeterReading {
    /// Held input peak, left then right, linear.
    pub input: [f32; 2],
    /// Held output peak, left then right, linear.
    pub output: [f32; 2],
    /// Gain reduction in decibels, 0 or more. Effects that do not reduce
    /// gain report 0.
    pub reduction_db: f32,
    /// Output correlation of left and right: 1 is mono, 0 unrelated, -1
    /// out of phase.
    pub correlation: f32,
    /// Share of the output's level that is side signal: 0 is mono, 0.5 as
    /// wide as unrelated channels, 1 only side.
    pub width: f32,
}

impl Default for MeterReading {
    fn default() -> Self {
        Self {
            input: [0.0; 2],
            output: [0.0; 2],
            reduction_db: 0.0,
            correlation: 1.0,
            width: 0.0,
        }
    }
}

/// One block's worth of audio for [`MeterTap::record`].
#[derive(Debug, Clone, Copy)]
pub struct MeterBlock<'a> {
    /// The effect's input, left then right.
    pub input: [&'a [f32]; 2],
    /// The effect's output, left then right.
    pub output: [&'a [f32]; 2],
    /// The most gain reduction during the block, in decibels.
    pub reduction_db: f32,
}

/// Shared by an effect's processor (the only writer, on the audio thread)
/// and its controller (readers on the UI thread). Writing never allocates,
/// locks or blocks. A reader may see fields from two different blocks,
/// which only matters for a display.
#[derive(Debug)]
pub struct MeterTap {
    input: [AtomicU32; 2],
    output: [AtomicU32; 2],
    reduction: AtomicU32,
    correlation: AtomicU32,
    width: AtomicU32,
    rate: AtomicU32,
}

fn cell(value: f32) -> AtomicU32 {
    AtomicU32::new(value.to_bits())
}

fn read(slot: &AtomicU32) -> f32 {
    f32::from_bits(slot.load(Ordering::Relaxed))
}

fn write(slot: &AtomicU32, value: f32) {
    slot.store(value.to_bits(), Ordering::Relaxed);
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0_f32, |most, sample| most.max(sample.abs()))
}

impl Default for MeterTap {
    fn default() -> Self {
        let rest = MeterReading::default();
        Self {
            input: [cell(0.0), cell(0.0)],
            output: [cell(0.0), cell(0.0)],
            reduction: cell(0.0),
            correlation: cell(rest.correlation),
            width: cell(rest.width),
            rate: cell(0.0),
        }
    }
}

impl MeterTap {
    /// A new tap to share.
    pub fn shared() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Records the rate the processor runs at. UI thread, in `prepare`.
    pub fn set_sample_rate(&self, rate: f64) {
        write(&self.rate, rate as f32);
    }

    /// Folds one block into the readings. Audio thread only.
    pub fn record(&self, block: MeterBlock<'_>) {
        let rate = read(&self.rate);
        let frames = block.output[0].len().min(block.output[1].len());
        if rate <= 0.0 || frames == 0 {
            return;
        }
        let seconds = frames as f32 / rate;
        let fall = (-seconds / METER_FALL_SECONDS).exp();
        for channel in 0..2 {
            let held = read(&self.input[channel]) * fall;
            write(&self.input[channel], held.max(peak(block.input[channel])));
            let held = read(&self.output[channel]) * fall;
            write(&self.output[channel], held.max(peak(block.output[channel])));
        }
        let recovered = read(&self.reduction) - REDUCTION_FALL_DB_PER_SECOND * seconds;
        write(&self.reduction, recovered.max(block.reduction_db).max(0.0));
        let (mut lr, mut ll, mut rr) = (0.0_f32, 0.0_f32, 0.0_f32);
        for (l, r) in block.output[0].iter().zip(block.output[1]) {
            lr += l * r;
            ll += l * l;
            rr += r * r;
        }
        if ll + rr <= STEREO_ENERGY_FLOOR * frames as f32 {
            return;
        }
        let settle = 1.0 - (-seconds / STEREO_SETTLE_SECONDS).exp();
        let correlation = (lr / (ll * rr).sqrt().max(f32::MIN_POSITIVE)).clamp(-1.0, 1.0);
        // Mid and side energies, from the channel sums: (l ± r)² / 4.
        let mid = (ll + rr + 2.0 * lr).max(0.0).sqrt();
        let side = (ll + rr - 2.0 * lr).max(0.0).sqrt();
        let width = side / (mid + side).max(f32::MIN_POSITIVE);
        let ease = |slot: &AtomicU32, target: f32| {
            let now = read(slot);
            write(slot, now + (target - now) * settle);
        };
        ease(&self.correlation, correlation);
        ease(&self.width, width);
    }

    /// The latest readings.
    pub fn reading(&self) -> MeterReading {
        MeterReading {
            input: [read(&self.input[0]), read(&self.input[1])],
            output: [read(&self.output[0]), read(&self.output[1])],
            reduction_db: read(&self.reduction),
            correlation: read(&self.correlation),
            width: read(&self.width),
        }
    }
}
