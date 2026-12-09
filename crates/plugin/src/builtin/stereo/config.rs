//! Stereo tool constants.

/// Registry id.
pub const STEREO_ID: &str = "openstudio.stereo";
/// Menu name.
pub(super) const NAME: &str = "Stereo";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const WIDTH: u32 = 0;
pub(super) const PAN: u32 = 1;
pub(super) const INVERT_LEFT: u32 = 2;
pub(super) const INVERT_RIGHT: u32 = 3;
pub(super) const MONO_BELOW: u32 = 4;
pub(super) const OUTPUT: u32 = 5;

/// Parameter names.
pub(super) const WIDTH_NAME: &str = "Width";
pub(super) const PAN_NAME: &str = "Pan";
pub(super) const INVERT_LEFT_NAME: &str = "Invert left";
pub(super) const INVERT_RIGHT_NAME: &str = "Invert right";
pub(super) const MONO_BELOW_NAME: &str = "Mono below";
pub(super) const OUTPUT_NAME: &str = "Output";

/// Ranges and defaults.
pub(super) const WIDTH_RANGE: (f64, f64) = (0.0, 2.0);
pub(super) const WIDTH_DEFAULT: f64 = 1.0;
pub(super) const PAN_RANGE: (f64, f64) = (-1.0, 1.0);
pub(super) const PAN_DEFAULT: f64 = 0.0;
/// Zero turns the mono bass off.
pub(super) const MONO_BELOW_RANGE: (f64, f64) = (0.0, 500.0);
pub(super) const MONO_BELOW_DEFAULT: f64 = 0.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
/// Mono below frequencies under this many hertz count as off.
pub(super) const MONO_BELOW_MIN: f64 = 10.0;
