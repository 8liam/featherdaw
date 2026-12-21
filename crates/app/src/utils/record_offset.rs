//! The recording latency offset in the settings file.

use studio_project::{ProjectError, update_settings};

/// Keeps the round-trip correction for recorded input, in microseconds,
/// for the next launch.
pub(crate) fn save_record_offset(offset_us: i32) -> Result<(), ProjectError> {
    update_settings(|settings| settings.audio.record_offset_us = offset_us)
}
