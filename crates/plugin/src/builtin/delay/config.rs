//! Delay constants.

/// Registry id.
pub const DELAY_ID: &str = "openstudio.delay";
/// Menu name.
pub(super) const NAME: &str = "Delay";
/// Maker shown for built-ins.
pub(super) const VENDOR: &str = "openstudio";

/// Longest free delay time.
pub(super) const MAX_TIME_MS: f64 = 2_000.0;
/// Longest delay the buffer holds: one 4/4 bar at 60 bpm, for synced times.
pub(super) const BUFFER_MS: f64 = 4_000.0;
/// Seconds in a minute.
pub(super) const SECONDS_PER_MINUTE: f64 = 60.0;
/// Milliseconds in a second.
pub(super) const MS_PER_SECOND: f64 = 1_000.0;

/// Parameter ids. Saved in projects: never renumber.
pub(in crate::builtin) const TIME: u32 = 0;
pub(in crate::builtin) const FEEDBACK: u32 = 1;
pub(in crate::builtin) const MIX: u32 = 2;
pub(super) const SYNC: u32 = 3;
pub(super) const PING_PONG: u32 = 4;
pub(super) const FEEDBACK_LOW_PASS: u32 = 5;
pub(super) const FEEDBACK_HIGH_PASS: u32 = 6;

/// Parameter names.
pub(super) const TIME_NAME: &str = "Time";
pub(super) const FEEDBACK_NAME: &str = "Feedback";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const SYNC_NAME: &str = "Sync";
pub(super) const PING_PONG_NAME: &str = "Ping-pong";
pub(super) const FEEDBACK_LOW_PASS_NAME: &str = "Feedback low-pass";
pub(super) const FEEDBACK_HIGH_PASS_NAME: &str = "Feedback high-pass";

/// Sync choices: labels and their length in beats (quarter notes). Zero is
/// free time.
pub(super) const SYNC_LABELS: [&str; 10] = [
    "Off", "1/16", "1/8T", "1/8", "1/8D", "1/4T", "1/4", "1/4D", "1/2", "1/1",
];
pub(super) const SYNC_BEATS: [f64; 10] = [
    0.0,
    0.25,
    1.0 / 3.0,
    0.5,
    0.75,
    2.0 / 3.0,
    1.0,
    1.5,
    2.0,
    4.0,
];

/// Ranges and defaults.
pub(super) const TIME_RANGE: (f64, f64) = (1.0, MAX_TIME_MS);
pub(super) const TIME_DEFAULT: f64 = 300.0;
pub(super) const FEEDBACK_RANGE: (f64, f64) = (0.0, 0.95);
pub(super) const FEEDBACK_DEFAULT: f64 = 0.4;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.35;
pub(super) const SYNC_DEFAULT: usize = 0;
pub(super) const FEEDBACK_LOW_PASS_RANGE: (f64, f64) = (200.0, 20_000.0);
/// At or above this the low-pass is out of the path.
pub(super) const FEEDBACK_LOW_PASS_DEFAULT: f64 = 20_000.0;
pub(super) const FEEDBACK_HIGH_PASS_RANGE: (f64, f64) = (20.0, 2_000.0);
/// At or below this the high-pass is out of the path.
pub(super) const FEEDBACK_HIGH_PASS_DEFAULT: f64 = 20.0;
