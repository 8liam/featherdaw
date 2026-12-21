//! Tape constants.

/// Registry id.
pub const TAPE_ID: &str = "openstudio.tape";
/// Menu name.
pub(super) const NAME: &str = "Tape";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const DRIVE: u32 = 0;
pub(super) const BIAS: u32 = 1;
pub(super) const WOW: u32 = 2;
pub(super) const FLUTTER: u32 = 3;
pub(super) const HISS: u32 = 4;
pub(super) const BUMP: u32 = 5;
pub(super) const BUMP_FREQ: u32 = 6;
pub(super) const ROLL_OFF: u32 = 7;
pub(super) const MIX: u32 = 8;
pub(super) const OUTPUT: u32 = 9;

/// Parameter names.
pub(super) const DRIVE_NAME: &str = "Drive";
pub(super) const BIAS_NAME: &str = "Bias";
pub(super) const WOW_NAME: &str = "Wow";
pub(super) const FLUTTER_NAME: &str = "Flutter";
pub(super) const HISS_NAME: &str = "Hiss";
pub(super) const BUMP_NAME: &str = "Head bump";
pub(super) const BUMP_FREQ_NAME: &str = "Bump freq";
pub(super) const ROLL_OFF_NAME: &str = "Roll-off";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const OUTPUT_NAME: &str = "Output";

/// Ranges and defaults.
pub(super) const DRIVE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const DRIVE_DEFAULT: f64 = 6.0;
/// Bias tilts the curve so one half saturates first: even harmonics.
pub(super) const BIAS_RANGE: (f64, f64) = (-1.0, 1.0);
pub(super) const BIAS_DEFAULT: f64 = 0.2;
pub(super) const WOW_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const WOW_DEFAULT: f64 = 0.15;
pub(super) const FLUTTER_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const FLUTTER_DEFAULT: f64 = 0.1;
pub(super) const HISS_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const HISS_DEFAULT: f64 = 0.0;
pub(super) const BUMP_RANGE: (f64, f64) = (0.0, 9.0);
pub(super) const BUMP_DEFAULT: f64 = 3.0;
pub(super) const BUMP_FREQ_RANGE: (f64, f64) = (40.0, 160.0);
pub(super) const BUMP_FREQ_DEFAULT: f64 = 80.0;
pub(super) const ROLL_OFF_RANGE: (f64, f64) = (2_000.0, 20_000.0);
pub(super) const ROLL_OFF_DEFAULT: f64 = 14_000.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;

/// Bias at the end of its knob, as an offset into the tanh curve.
pub(super) const BIAS_SCALE: f32 = 0.6;
/// Fixed delay the wow and flutter swing around, in ms. Reported as latency.
pub(super) const CENTER_MS: f64 = 4.0;
/// Wow: slow pitch drift. Depth at full knob in ms, and rate in Hz.
pub(super) const WOW_DEPTH_MS: f64 = 2.5;
pub(super) const WOW_HZ: f64 = 0.55;
/// Flutter: fast pitch wobble. Depth at full knob in ms, and rate in Hz.
pub(super) const FLUTTER_DEPTH_MS: f64 = 0.25;
pub(super) const FLUTTER_HZ: f64 = 6.5;
/// A second, slower flutter component, as a share of the first's depth.
pub(super) const FLUTTER_SCRAPE: f64 = 0.35;
pub(super) const FLUTTER_SCRAPE_HZ: f64 = 2.7;
/// Hiss level at full knob, dBFS.
pub(super) const HISS_MAX_DB: f32 = -42.0;
/// Hiss pre-emphasis: share of the previous sample subtracted (tilts up).
pub(super) const HISS_TILT: f32 = 0.6;
/// Q of the head-bump shelf; above Butterworth so it humps before it shelves.
pub(super) const BUMP_Q: f64 = 1.1;
/// Points in the editor's transfer curve.
pub(super) const CURVE_POINTS: usize = 96;
/// Filter state below this is zeroed after each block, so a silent tail
/// never goes denormal.
pub(super) const FILTER_FLOOR: f64 = 1.0e-20;
