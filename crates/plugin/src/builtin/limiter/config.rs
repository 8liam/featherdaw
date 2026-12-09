//! Limiter constants.

/// Registry id.
pub const LIMITER_ID: &str = "openstudio.limiter";
/// Menu name.
pub(super) const NAME: &str = "Limiter";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const GAIN: u32 = 0;
pub(super) const CEILING: u32 = 1;
pub(super) const RELEASE: u32 = 2;
pub(super) const LOOKAHEAD: u32 = 3;

/// Parameter names.
pub(super) const GAIN_NAME: &str = "Gain";
pub(super) const CEILING_NAME: &str = "Ceiling";
pub(super) const RELEASE_NAME: &str = "Release";
pub(super) const LOOKAHEAD_NAME: &str = "Lookahead";

/// Ranges and defaults.
pub(super) const GAIN_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const GAIN_DEFAULT: f64 = 0.0;
pub(super) const CEILING_RANGE: (f64, f64) = (-12.0, 0.0);
pub(super) const CEILING_DEFAULT: f64 = -0.3;
pub(super) const RELEASE_RANGE: (f64, f64) = (1.0, 1_000.0);
pub(super) const RELEASE_DEFAULT: f64 = 100.0;
pub(super) const LOOKAHEAD_RANGE: (f64, f64) = (0.5, 10.0);
pub(super) const LOOKAHEAD_DEFAULT: f64 = 3.0;

/// Weights of the four-point midpoint interpolator that estimates the peak
/// between two samples: `(-a + 9b + 9c - d) / 16`.
pub(super) const MIDPOINT_OUTER: f32 = -1.0 / 16.0;
pub(super) const MIDPOINT_INNER: f32 = 9.0 / 16.0;
