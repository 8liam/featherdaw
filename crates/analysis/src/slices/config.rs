//! Slicing constants.

/// Most slices one loop is cut into. Later transients are dropped.
pub const MAX_SLICES: usize = 64;
/// Distance either side of a coarse spectral-flux onset searched for the
/// exact transient, in seconds. Covers the flux frame's half window.
pub const REFINE_RADIUS_SECS: f64 = 0.035;
/// Energy window before and after a candidate position, in seconds.
pub const RISE_WINDOW_SECS: f64 = 0.002;
/// Refined transients closer than this merge into the earlier one, in seconds.
pub const MERGE_GAP_SECS: f64 = 0.02;
/// Sensitivity that finds the same transients as the library analysis.
pub const DEFAULT_SENSITIVITY: f32 = 0.5;
/// How much the detection margin shrinks from sensitivity 0 to 0.5, and
/// again from 0.5 to 1. At 0 only hits near the loudest one count (60 % of
/// the largest flux); at 1 a rise of under 1 % does.
pub const SENSITIVITY_SPAN: f32 = 8.5;
/// A last beat slice shorter than this share of a full one joins the slice
/// before it, so a loop a few frames too long gets no sliver at its end.
pub const BEAT_SLIVER: f64 = 0.05;
