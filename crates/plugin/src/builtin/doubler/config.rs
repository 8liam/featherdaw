//! Doubler constants.

/// Registry id.
pub const DOUBLER_ID: &str = "openstudio.doubler";
/// Menu name.
pub(super) const NAME: &str = "Doubler";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const VOICES: u32 = 0;
pub(super) const DELAY: u32 = 1;
pub(super) const VARIATION: u32 = 2;
pub(super) const WIDTH: u32 = 3;
pub(super) const MIX: u32 = 4;
pub(super) const LOW_CUT: u32 = 5;

/// Parameter names.
pub(super) const VOICES_NAME: &str = "Voices";
pub(super) const DELAY_NAME: &str = "Delay";
pub(super) const VARIATION_NAME: &str = "Variation";
pub(super) const WIDTH_NAME: &str = "Width";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const LOW_CUT_NAME: &str = "Low cut";

/// Ranges and defaults.
pub(super) const VOICES_RANGE: (f64, f64) = (2.0, MAX_VOICES as f64);
pub(super) const VOICES_DEFAULT: f64 = 2.0;
pub(super) const DELAY_RANGE: (f64, f64) = (5.0, 40.0);
pub(super) const DELAY_DEFAULT: f64 = 14.0;
pub(super) const VARIATION_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const VARIATION_DEFAULT: f64 = 0.5;
pub(super) const WIDTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const WIDTH_DEFAULT: f64 = 0.8;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.4;
pub(super) const LOW_CUT_RANGE: (f64, f64) = (20.0, 1_000.0);
pub(super) const LOW_CUT_DEFAULT: f64 = 150.0;

/// Most doubled voices.
pub(super) const MAX_VOICES: usize = 4;
/// Each voice's delay as a multiple of Delay, so no two line up.
pub(super) const DELAY_SPREAD: [f64; MAX_VOICES] = [1.0, 1.45, 0.72, 1.9];
/// Where each voice sits, -1 left to 1 right, at full Width.
pub(super) const PANS: [f32; MAX_VOICES] = [-1.0, 1.0, -0.55, 0.55];
/// Slow drift of each voice's delay, in Hz, and its depth in ms at full
/// Variation. A drifting delay bends the pitch a few cents.
pub(super) const DRIFT_HZ: [f32; MAX_VOICES] = [0.37, 0.53, 0.29, 0.43];
pub(super) const DRIFT_MS: f64 = 1.5;
/// Faster, shallower wobble on top of the drift, for timing looseness.
pub(super) const WOBBLE_HZ: [f32; MAX_VOICES] = [1.7, 2.3, 1.3, 2.9];
pub(super) const WOBBLE_MS: f64 = 0.25;
/// Starting phase of each voice's drift, in cycles.
pub(super) const DRIFT_PHASES: [f32; MAX_VOICES] = [0.0, 0.31, 0.62, 0.87];
/// How fast a changed Delay glides, in ms, so turning it does not click.
pub(super) const GLIDE_MS: f64 = 60.0;
/// Milliseconds in a second.
pub(super) const MS_PER_SECOND: f64 = 1_000.0;
/// Q of the low cut on the doubles.
pub(super) const LOW_CUT_Q: f64 = std::f64::consts::FRAC_1_SQRT_2;

/// Editor picture: the time shown, as a multiple of the longest delay.
pub(super) const PICTURE_SPAN: f64 = 1.15;
