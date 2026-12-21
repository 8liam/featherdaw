//! The recording latency offset in the settings file.

use studio_project::{ProjectError, load_settings, save_settings};

/// Keeps the round-trip correction for recorded input, in microseconds,
/// for the next launch.
pub(crate) fn save_record_offset(offset_us: i32) -> Result<(), ProjectError> {
    let mut settings = load_settings()?;
    if settings.audio.record_offset_us == offset_us {
        return Ok(());
    }
    settings.audio.record_offset_us = offset_us;
    save_settings(&settings)
}
