//! Peak meters.

use studio_core::StereoPeak;

use crate::config::{METER_DECAY_DB_PER_SECOND, METER_FLOOR};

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

/// The next reading of a stereo meter.
pub(crate) fn fall_stereo(previous: StereoPeak, block: StereoPeak, decay: f32) -> StereoPeak {
    StereoPeak {
        left: fall(previous.left, block.left, decay),
        right: fall(previous.right, block.right, decay),
    }
}
