//! Chorus constants.

/// Registry id.
pub const CHORUS_ID: &str = "openstudio.chorus";
/// Menu name.
pub(super) const NAME: &str = "Chorus";

/// Parameter ids. Saved in projects: never renumber.
pub(in crate::builtin) const RATE: u32 = 0;
pub(in crate::builtin) const DEPTH: u32 = 1;
pub(super) const DELAY: u32 = 2;
pub(super) const SPREAD: u32 = 3;
pub(in crate::builtin) const MIX: u32 = 4;

/// Parameter names.
pub(super) const RATE_NAME: &str = "Rate";
pub(super) const DEPTH_NAME: &str = "Depth";
pub(super) const DELAY_NAME: &str = "Delay";
pub(super) const SPREAD_NAME: &str = "Spread";
pub(super) const MIX_NAME: &str = "Mix";

/// Ranges and defaults.
pub(super) const RATE_RANGE: (f64, f64) = (0.05, 10.0);
pub(super) const RATE_DEFAULT: f64 = 0.8;
pub(super) const DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DEPTH_DEFAULT: f64 = 0.5;
pub(super) const DELAY_RANGE: (f64, f64) = (5.0, 40.0);
pub(super) const DELAY_DEFAULT: f64 = 15.0;
pub(super) const SPREAD_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SPREAD_DEFAULT: f64 = 0.5;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.5;

/// Delay swing at full depth, in milliseconds either side of the delay.
pub(super) const MAX_SWING_MS: f64 = 4.0;
/// The second voice runs this far (in cycles) behind the first.
pub(super) const VOICE_OFFSET: f32 = 0.5;
/// The right channel's LFO leads by this many cycles at full spread.
pub(super) const SPREAD_CYCLES: f32 = 0.5;
