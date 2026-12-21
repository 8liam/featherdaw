//! Peak meters.

use studio_core::StereoPeak;

use crate::config::{METER_DECAY_DB_PER_SECOND, METER_FLOOR, RMS_SECONDS};

/// Gain a meter keeps after `frames` of silence.
pub(crate) fn decay_over(frames: usize, sample_rate: u32) -> f32 {
    let seconds = frames as f32 / sample_rate as f32;
    studio_utils::gain::db_to_linear(-METER_DECAY_DB_PER_SECOND * seconds)
}

/// The next reading of one meter side.
pub(crate) fn fall(previous: f32, block_peak: f32, decay: f32) -> f32 {
    let value = block_peak.max(previous * decay);
    if value < METER_FLOOR { 0.0 } else { value }
}

/// Share of the old mean square an RMS meter keeps after `frames`.
pub(crate) fn mean_square_coefficient(frames: usize, sample_rate: u32) -> f32 {
    (-(frames as f32) / (sample_rate.max(1) as f32 * RMS_SECONDS)).exp()
}

/// The next smoothed mean square from a block's summed `energy` over
/// `frames`. Values below the meter floor read as silence.
pub(crate) fn smooth_power(
    previous: StereoPeak,
    energy: StereoPeak,
    frames: usize,
    keep: f32,
) -> StereoPeak {
    let frames = frames.max(1) as f32;
    let side = |old: f32, sum: f32| {
        let value = old * keep + sum / frames * (1.0 - keep);
        if value < METER_FLOOR * METER_FLOOR {
            0.0
        } else {
            value
        }
    };
    StereoPeak {
        left: side(previous.left, energy.left),
        right: side(previous.right, energy.right),
    }
}

/// The next reading of a stereo meter.
pub(crate) fn fall_stereo(previous: StereoPeak, block: StereoPeak, decay: f32) -> StereoPeak {
    StereoPeak {
        left: fall(previous.left, block.left, decay),
        right: fall(previous.right, block.right, decay),
    }
}
