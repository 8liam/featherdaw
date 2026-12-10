//! Overlay constants.

use std::time::Duration;

/// Window of the frame figures.
pub(super) const RATE_WINDOW: Duration = Duration::from_secs(1);
/// How often the numbers are logged while the overlay is shown.
pub(super) const LOG_INTERVAL: Duration = Duration::from_secs(5);
/// Distance from the top right corner, in pixels.
pub(super) const INSET: f32 = 8.0;
/// Padding inside the box, in pixels.
pub(super) const PADDING: f32 = 6.0;
/// Milliseconds per second.
pub(super) const MS_PER_SECOND: f64 = 1000.0;
/// Percent per unit.
pub(super) const PERCENT: f32 = 100.0;
