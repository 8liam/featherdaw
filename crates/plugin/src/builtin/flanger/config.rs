//! Flanger constants.

/// Registry id.
pub const FLANGER_ID: &str = "openstudio.flanger";
/// Menu name.
pub(super) const NAME: &str = "Flanger";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const RATE: u32 = 0;
pub(super) const DEPTH: u32 = 1;
pub(super) const DELAY: u32 = 2;
pub(super) const FEEDBACK: u32 = 3;
pub(super) const SPREAD: u32 = 4;
pub(super) const MIX: u32 = 5;

/// Parameter names.
pub(super) const RATE_NAME: &str = "Rate";
pub(super) const DEPTH_NAME: &str = "Depth";
pub(super) const DELAY_NAME: &str = "Delay";
pub(super) const FEEDBACK_NAME: &str = "Feedback";
pub(super) const SPREAD_NAME: &str = "Spread";
pub(super) const MIX_NAME: &str = "Mix";

/// Ranges and defaults.
pub(super) const RATE_RANGE: (f64, f64) = (0.02, 5.0);
pub(super) const RATE_DEFAULT: f64 = 0.3;
pub(super) const DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DEPTH_DEFAULT: f64 = 0.7;
pub(super) const DELAY_RANGE: (f64, f64) = (0.2, 10.0);
pub(super) const DELAY_DEFAULT: f64 = 2.0;
pub(super) const FEEDBACK_RANGE: (f64, f64) = (-0.95, 0.95);
pub(super) const FEEDBACK_DEFAULT: f64 = 0.5;
pub(super) const SPREAD_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SPREAD_DEFAULT: f64 = 0.5;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.5;

/// Share of the delay that the LFO sweeps at full depth. Keeps the delay
/// above zero.
pub(super) const MAX_SWEEP: f64 = 0.9;
/// The right channel's LFO leads by this many cycles at full spread.
pub(super) const SPREAD_CYCLES: f32 = 0.5;
