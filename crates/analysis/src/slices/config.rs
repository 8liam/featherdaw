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
