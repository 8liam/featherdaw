//! Overlay constants.

use std::time::Duration;

/// Frames kept for the percentiles.
pub(super) const SAMPLE_FRAMES: usize = 600;
/// Window of the frames per second figure.
pub(super) const RATE_WINDOW: Duration = Duration::from_secs(1);
/// How often the numbers are logged while the overlay is shown.
pub(super) const LOG_INTERVAL: Duration = Duration::from_secs(5);
/// Distance from the top right corner, in pixels.
pub(super) const INSET: f32 = 8.0;
/// Padding inside the box, in pixels.
pub(super) const PADDING: f32 = 6.0;
/// Percentiles shown, as fractions.
pub(super) const MEDIAN: f64 = 0.50;
pub(super) const TAIL: f64 = 0.99;
