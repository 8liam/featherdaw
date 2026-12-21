//! De-esser constants.

/// Registry id.
pub const DEESSER_ID: &str = "openstudio.deesser";
/// Menu name.
pub(super) const NAME: &str = "De-esser";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const FREQUENCY: u32 = 0;
pub(super) const THRESHOLD: u32 = 1;
pub(super) const RANGE: u32 = 2;
pub(super) const MODE: u32 = 3;
pub(super) const LISTEN: u32 = 4;
pub(super) const RELEASE: u32 = 5;

/// Parameter names.
pub(super) const FREQUENCY_NAME: &str = "Frequency";
pub(super) const THRESHOLD_NAME: &str = "Threshold";
pub(super) const RANGE_NAME: &str = "Range";
pub(super) const MODE_NAME: &str = "Mode";
pub(super) const LISTEN_NAME: &str = "Listen";
pub(super) const RELEASE_NAME: &str = "Release";

/// Where the reduction applies: the band above the frequency, or the whole
/// signal.
pub(super) const MODE_LABELS: &[&str] = &["Split", "Wide"];
pub(super) const MODE_SPLIT: usize = 0;
pub(super) const MODE_WIDE: usize = 1;

/// Ranges and defaults.
pub(super) const FREQUENCY_RANGE: (f64, f64) = (3_000.0, 12_000.0);
pub(super) const FREQUENCY_DEFAULT: f64 = 5_500.0;
pub(super) const THRESHOLD_RANGE: (f64, f64) = (-60.0, 0.0);
pub(super) const THRESHOLD_DEFAULT: f64 = -30.0;
pub(super) const RANGE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const RANGE_DEFAULT: f64 = 8.0;
pub(super) const RELEASE_RANGE: (f64, f64) = (10.0, 250.0);
pub(super) const RELEASE_DEFAULT: f64 = 60.0;

/// Detector attack, in ms: fast enough to catch the front of an "s".
pub(super) const ATTACK_MS: f64 = 0.5;
/// Q of each Butterworth stage of the 4th-order detector high-pass.
pub(super) const DETECTOR_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;
/// How much of the level over the threshold is taken off: 1 holds the
/// band at the threshold, until the range runs out.
pub(super) const OVER_SHARE: f32 = 1.0;

/// Editor picture: the gain at full reduction is drawn over this range.
pub(super) const PICTURE_RANGE_DB: f64 = 24.0;
