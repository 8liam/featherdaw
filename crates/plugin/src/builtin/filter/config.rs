//! Filter constants.

/// Registry id.
pub const FILTER_ID: &str = "openstudio.filter";
/// Menu name.
pub(super) const NAME: &str = "Filter";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const MODE: u32 = 0;
pub(super) const CUTOFF: u32 = 1;
pub(super) const RESONANCE: u32 = 2;
pub(super) const DRIVE: u32 = 3;

/// Parameter names.
pub(super) const MODE_NAME: &str = "Mode";
pub(super) const CUTOFF_NAME: &str = "Cutoff";
pub(super) const RESONANCE_NAME: &str = "Resonance";
pub(super) const DRIVE_NAME: &str = "Drive";

/// Mode labels, in value order.
pub(super) const MODE_LABELS: [&str; 4] = ["Low-pass", "High-pass", "Band-pass", "Notch"];
pub(super) const LOW_PASS: u32 = 0;
pub(super) const HIGH_PASS: u32 = 1;
pub(super) const BAND_PASS: u32 = 2;
pub(super) const NOTCH: u32 = 3;

/// Ranges and defaults.
pub(super) const CUTOFF_RANGE: (f64, f64) = (20.0, 20_000.0);
pub(super) const CUTOFF_DEFAULT: f64 = 1_000.0;
pub(super) const RESONANCE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const RESONANCE_DEFAULT: f64 = 0.3;
pub(super) const DRIVE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const DRIVE_DEFAULT: f64 = 0.0;

/// Damping at zero resonance (Q of one half) and at full resonance.
pub(super) const DAMPING_MAX: f32 = 2.0;
pub(super) const DAMPING_MIN: f32 = 0.04;
/// Drive below this many decibels fades in from clean.
pub(super) const DRIVE_FADE_DB: f32 = 1.0;
