//! Delay constants.

/// Registry id.
pub const DELAY_ID: &str = "openstudio.delay";
/// Menu name.
pub(super) const NAME: &str = "Delay";
/// Maker shown for built-ins.
pub(super) const VENDOR: &str = "openstudio";

/// Longest delay; sets the buffer size allocated in `prepare`.
pub(super) const MAX_TIME_MS: f64 = 2_000.0;
/// Milliseconds in a second.
pub(super) const MS_PER_SECOND: f64 = 1_000.0;

/// Parameter ids. Saved in projects: never renumber.
pub(super) const TIME: u32 = 0;
pub(super) const FEEDBACK: u32 = 1;
pub(super) const MIX: u32 = 2;

/// Parameter names.
pub(super) const TIME_NAME: &str = "Time";
pub(super) const FEEDBACK_NAME: &str = "Feedback";
pub(super) const MIX_NAME: &str = "Mix";

/// Ranges and defaults.
pub(super) const TIME_RANGE: (f64, f64) = (1.0, MAX_TIME_MS);
pub(super) const TIME_DEFAULT: f64 = 300.0;
pub(super) const FEEDBACK_RANGE: (f64, f64) = (0.0, 0.95);
pub(super) const FEEDBACK_DEFAULT: f64 = 0.4;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.35;
