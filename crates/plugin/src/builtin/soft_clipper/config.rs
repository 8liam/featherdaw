//! Soft clipper constants.

/// Registry id.
pub const SOFT_CLIPPER_ID: &str = "openstudio.soft_clipper";
/// Menu name.
pub(super) const NAME: &str = "Soft Clipper";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const INPUT: u32 = 0;
pub(super) const THRESHOLD: u32 = 1;
pub(super) const KNEE: u32 = 2;
pub(super) const OVERSAMPLING: u32 = 3;
pub(super) const OUTPUT: u32 = 4;

/// Parameter names.
pub(super) const INPUT_NAME: &str = "Input";
pub(super) const THRESHOLD_NAME: &str = "Threshold";
pub(super) const KNEE_NAME: &str = "Knee";
pub(super) const OVERSAMPLING_NAME: &str = "Oversampling";
pub(super) const OUTPUT_NAME: &str = "Output";

/// Oversampling choices, in menu order.
pub(super) const OVERSAMPLING_LABELS: [&str; 3] = ["Off", "2x", "4x"];

/// Ranges and defaults.
pub(super) const INPUT_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const INPUT_DEFAULT: f64 = 0.0;
pub(super) const THRESHOLD_RANGE: (f64, f64) = (-24.0, 0.0);
pub(super) const THRESHOLD_DEFAULT: f64 = -3.0;
pub(super) const KNEE_RANGE: (f64, f64) = (0.0, 12.0);
pub(super) const KNEE_DEFAULT: f64 = 3.0;
pub(super) const OVERSAMPLING_DEFAULT: usize = 1;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
