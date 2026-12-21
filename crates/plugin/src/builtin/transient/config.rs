//! Transient shaper constants.

/// Registry id.
pub const TRANSIENT_ID: &str = "openstudio.transient";
/// Menu name.
pub(super) const NAME: &str = "Transient Shaper";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const ATTACK: u32 = 0;
pub(super) const SUSTAIN: u32 = 1;
pub(super) const SENSITIVITY: u32 = 2;
pub(super) const OUTPUT: u32 = 3;
pub(super) const SPLIT: u32 = 4;
pub(super) const BAND: u32 = 5;
pub(super) const DRIVE: u32 = 6;

/// Parameter names.
pub(super) const ATTACK_NAME: &str = "Attack";
pub(super) const SUSTAIN_NAME: &str = "Sustain";
pub(super) const SENSITIVITY_NAME: &str = "Sensitivity";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const SPLIT_NAME: &str = "Split";
pub(super) const BAND_NAME: &str = "Band";
pub(super) const DRIVE_NAME: &str = "Drive";

/// Which part of the signal the shaper works on.
pub(super) const BAND_LABELS: [&str; 3] = ["Full", "Low", "High"];
pub(super) const BAND_FULL: usize = 0;
pub(super) const BAND_LOW: usize = 1;
pub(super) const BAND_HIGH: usize = 2;

/// Ranges and defaults.
pub(super) const ATTACK_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const ATTACK_DEFAULT: f64 = 0.0;
pub(super) const SUSTAIN_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const SUSTAIN_DEFAULT: f64 = 0.0;
pub(super) const SENSITIVITY_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SENSITIVITY_DEFAULT: f64 = 0.5;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
pub(super) const SPLIT_RANGE: (f64, f64) = (40.0, 16_000.0);
pub(super) const SPLIT_DEFAULT: f64 = 250.0;
pub(super) const DRIVE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const DRIVE_DEFAULT: f64 = 0.0;
/// Drive below this many decibels fades in from clean.
pub(super) const DRIVE_FADE_DB: f32 = 1.0;

/// Release of the peak envelope the four followers track, in ms. It
/// rides over single waveform cycles so a steady tone reads as steady.
pub(super) const ENVELOPE_RELEASE_MS: f64 = 20.0;
/// Detector times in ms. The attack detector compares a fast-rising and a
/// slow-rising follower; the sustain detector a fast-falling and a
/// slow-falling one.
pub(super) const FAST_MS: f64 = 0.5;
pub(super) const SLOW_RISE_MS: f64 = 25.0;
pub(super) const FALL_MS: f64 = 30.0;
pub(super) const SLOW_FALL_MS: f64 = 400.0;
/// Difference between followers, in dB, that gives the full gain change at
/// the lowest and the highest sensitivity.
pub(super) const RANGE_AT_LOW_SENSITIVITY_DB: f32 = 24.0;
pub(super) const RANGE_AT_HIGH_SENSITIVITY_DB: f32 = 3.0;
/// Levels under this, in dBFS, are left alone so noise is not pumped.
pub(super) const GATE_DB: f32 = -60.0;

/// Editor picture: a drum-like hit, its onset and decay in milliseconds,
/// the time shown, and the gain at the top edge.
pub(super) const HIT_ONSET_MS: f64 = 1.5;
pub(super) const HIT_DECAY_MS: f64 = 90.0;
pub(super) const HIT_SPAN_MS: f64 = 300.0;
/// How long the attack gain lasts after the onset, in milliseconds.
pub(super) const HIT_ATTACK_MS: f64 = 12.0;
pub(super) const HIT_TOP_GAIN: f64 = 4.0;
/// Where the hit starts, as a share of the width.
pub(super) const HIT_START: f64 = 0.05;
