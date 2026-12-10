//! Formatting thresholds and labels.

/// Gains at or below this level read as silence.
pub(super) const SILENCE_DB: f32 = -96.0;
/// Decibels per decade of linear amplitude.
pub(super) const DB_PER_DECADE: f32 = 20.0;
/// Values closer to zero than this print as zero.
pub(super) const ZERO_DB: f32 = 0.05;
/// Pan closer to the middle than this reads as centered.
pub(super) const CENTER_PAN: f32 = 0.005;
pub(super) const PERCENT: f32 = 100.0;

pub(super) const SILENCE: &str = "-inf dB";
pub(super) const CENTER: &str = "Center";
pub(super) const LEFT: &str = "left";
pub(super) const RIGHT: &str = "right";
