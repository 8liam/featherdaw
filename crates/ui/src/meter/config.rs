//! Meter scale and hold behavior.

pub(super) const WARNING_START: f32 = 0.72;
pub(super) const CLIP_START: f32 = 0.92;
pub(super) const HOLD_SECONDS: f32 = 0.65;
pub(super) const FALL_PER_SECOND: f32 = 0.8;
pub(super) const GAP: f32 = 2.0;
pub(super) const MARK: f32 = 1.0;
pub(super) const FLOOR_DB: f32 = -54.0;
/// Opacity of the peak bar above the RMS level.
pub(super) const PEAK_OVER_RMS_OPACITY: f32 = 0.45;
