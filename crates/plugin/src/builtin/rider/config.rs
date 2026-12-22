//! Vocal Rider constants.

/// Registry id.
pub const RIDER_ID: &str = "openstudio.rider";
/// Menu name.
pub(super) const NAME: &str = "Vocal Rider";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const TARGET: u32 = 0;
pub(super) const RANGE: u32 = 1;
pub(super) const SPEED: u32 = 2;
pub(super) const GATE: u32 = 3;
pub(super) const OUTPUT: u32 = 4;

/// Parameter names.
pub(super) const TARGET_NAME: &str = "Target";
pub(super) const RANGE_NAME: &str = "Range";
pub(super) const SPEED_NAME: &str = "Speed";
pub(super) const GATE_NAME: &str = "Gate";
pub(super) const OUTPUT_NAME: &str = "Output";

/// Ranges and defaults.
pub(super) const TARGET_RANGE: (f64, f64) = (-40.0, -6.0);
pub(super) const TARGET_DEFAULT: f64 = -18.0;
pub(super) const RANGE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const RANGE_DEFAULT: f64 = 12.0;
pub(super) const SPEED_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SPEED_DEFAULT: f64 = 0.5;
pub(super) const GATE_RANGE: (f64, f64) = (-80.0, -30.0);
pub(super) const GATE_DEFAULT: f64 = -50.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;

/// Time of the gain move at Speed 0 and at Speed 1, in ms.
pub(super) const SLOWEST_MS: f64 = 3_000.0;
pub(super) const FASTEST_MS: f64 = 80.0;
/// Window of the level detector, in ms: long enough to hear words, not
/// single cycles.
pub(super) const WINDOW_MS: f64 = 40.0;
/// Decibels per decade of power.
pub(super) const DB_PER_POWER_DECADE: f32 = 10.0;
/// Power under which the detector reads silence.
pub(super) const POWER_FLOOR: f32 = 1.0e-12;
