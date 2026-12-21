//! Delay constants.

/// Registry id.
pub const DELAY_ID: &str = "openstudio.delay";
/// Menu name.
pub(super) const NAME: &str = "Delay";
/// Maker shown for built-ins.
pub(super) const VENDOR: &str = "FeatherDAW";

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
pub(super) const SPREAD: u32 = 7;
pub(super) const FEEDBACK_RESONANCE: u32 = 8;
pub(super) const MOD_RATE: u32 = 9;
pub(super) const MOD_DEPTH: u32 = 10;
pub(super) const DIFFUSION: u32 = 11;
pub(super) const DRIVE: u32 = 12;
pub(super) const DUCKING: u32 = 13;
pub(super) const SMEAR: u32 = 14;

/// Parameter names.
pub(super) const TIME_NAME: &str = "Time";
pub(super) const FEEDBACK_NAME: &str = "Feedback";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const SYNC_NAME: &str = "Sync";
pub(super) const PING_PONG_NAME: &str = "Ping-pong";
pub(super) const FEEDBACK_LOW_PASS_NAME: &str = "Feedback low-pass";
pub(super) const FEEDBACK_HIGH_PASS_NAME: &str = "Feedback high-pass";
pub(super) const SPREAD_NAME: &str = "Stereo offset";
pub(super) const FEEDBACK_RESONANCE_NAME: &str = "Feedback resonance";
pub(super) const MOD_RATE_NAME: &str = "Mod rate";
pub(super) const MOD_DEPTH_NAME: &str = "Mod depth";
pub(super) const DIFFUSION_NAME: &str = "Diffusion";
pub(super) const DRIVE_NAME: &str = "Drive";
pub(super) const DUCKING_NAME: &str = "Ducking";
pub(super) const SMEAR_NAME: &str = "Smear";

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

/// The right channel's time is the left's times `1 + offset`.
pub(super) const SPREAD_RANGE: (f64, f64) = (0.0, 0.5);
pub(super) const SPREAD_DEFAULT: f64 = 0.0;
/// Zero keeps the gentle one-pole feedback filters; above it they become
/// resonant 2-pole filters.
pub(super) const FEEDBACK_RESONANCE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const FEEDBACK_RESONANCE_DEFAULT: f64 = 0.0;
/// Q of the resonant feedback filters at the lowest and full resonance.
pub(super) const RESONANCE_Q_MIN: f64 = 0.707;
pub(super) const RESONANCE_Q_MAX: f64 = 8.0;
pub(super) const MOD_RATE_RANGE: (f64, f64) = (0.05, 10.0);
pub(super) const MOD_RATE_DEFAULT: f64 = 0.5;
/// Peak-to-peak swing of the delay time, in ms. Zero turns modulation off.
pub(super) const MOD_DEPTH_RANGE: (f64, f64) = (0.0, 10.0);
pub(super) const MOD_DEPTH_DEFAULT: f64 = 0.0;
/// Phase offset of the right channel's modulation, in cycles.
pub(super) const MOD_STEREO_PHASE: f32 = 0.25;
pub(super) const DIFFUSION_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DIFFUSION_DEFAULT: f64 = 0.0;
/// All-pass gain of the diffusers at full diffusion.
pub(super) const DIFFUSION_MAX_GAIN: f32 = 0.7;
/// Diffuser lengths in ms, per channel; the right is detuned from the left.
pub(super) const DIFFUSER_MS: [[f64; 2]; 2] = [[4.7, 11.3], [5.3, 12.7]];
pub(super) const DRIVE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const DRIVE_DEFAULT: f64 = 0.0;
/// Drive below this many decibels fades in from clean.
pub(super) const DRIVE_FADE_DB: f32 = 1.0;
/// How far the echoes duck under the input, 0 to 1.
pub(super) const DUCKING_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DUCKING_DEFAULT: f64 = 0.0;
/// Input level that ducks the echoes fully.
pub(super) const DUCK_FULL_LEVEL: f32 = 0.25;
/// Ducking follower times, in ms.
pub(super) const DUCK_ATTACK_MS: f64 = 5.0;
pub(super) const DUCK_RELEASE_MS: f64 = 250.0;
/// Smear runs each repeat through a longer all-pass chain inside the loop,
/// so the repeats blur into a pad.
pub(super) const SMEAR_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SMEAR_DEFAULT: f64 = 0.0;
/// All-pass gain of the smear chain at full smear.
pub(super) const SMEAR_MAX_GAIN: f32 = 0.7;
/// Smear all-pass lengths in ms, per channel; the right is detuned.
pub(super) const SMEAR_MS: [[f64; 4]; 2] = [[13.7, 23.3, 37.1, 59.3], [14.9, 25.1, 39.7, 61.7]];

/// Editor pictures: echoes the tap picture shows, the beat length it
/// assumes for synced times (120 BPM), and the level of the first echo
/// before the mix.
pub(super) const PICTURE_ECHOES: usize = 8;
pub(super) const PICTURE_BEAT_MS: f64 = 500.0;
