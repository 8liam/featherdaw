//! Reverb constants.

/// Registry id.
pub const REVERB_ID: &str = "openstudio.reverb";
/// Menu name.
pub(super) const NAME: &str = "Reverb";

/// Parameter ids. Saved in projects: never renumber.
pub(in crate::builtin) const SIZE: u32 = 0;
pub(in crate::builtin) const DECAY: u32 = 1;
pub(super) const DAMPING: u32 = 2;
pub(super) const PREDELAY: u32 = 3;
pub(super) const WIDTH: u32 = 4;
pub(in crate::builtin) const MIX: u32 = 5;

/// Parameter names.
pub(super) const SIZE_NAME: &str = "Size";
pub(super) const DECAY_NAME: &str = "Decay";
pub(super) const DAMPING_NAME: &str = "Damping";
pub(super) const PREDELAY_NAME: &str = "Predelay";
pub(super) const WIDTH_NAME: &str = "Width";
pub(super) const MIX_NAME: &str = "Mix";

/// Ranges and defaults.
pub(super) const SIZE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SIZE_DEFAULT: f64 = 0.5;
pub(super) const DECAY_RANGE: (f64, f64) = (100.0, 20_000.0);
pub(super) const DECAY_DEFAULT: f64 = 2_500.0;
pub(super) const DAMPING_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DAMPING_DEFAULT: f64 = 0.5;
pub(super) const PREDELAY_RANGE: (f64, f64) = (0.0, 200.0);
pub(super) const PREDELAY_DEFAULT: f64 = 10.0;
pub(super) const WIDTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const WIDTH_DEFAULT: f64 = 1.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.3;

/// Comb filter lengths at 44.1 kHz.
pub(super) const COMB_LENGTHS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
/// All-pass lengths at 44.1 kHz.
pub(super) const ALLPASS_LENGTHS: [usize; 4] = [556, 441, 341, 225];
/// Extra frames on the right channel's lines at 44.1 kHz.
pub(super) const STEREO_SPREAD: usize = 23;
/// The rate the tunings above are written for.
pub(super) const TUNING_RATE: f64 = 44_100.0;
/// Feedback of the all-pass stages.
pub(super) const ALLPASS_FEEDBACK: f32 = 0.5;
/// Size 0 and 1 scale the line lengths by `SIZE_SCALE_MIN` and
/// `SIZE_SCALE_MIN + 1`.
pub(super) const SIZE_SCALE_MIN: f64 = 0.5;
/// Longest scale, for allocation.
pub(super) const SIZE_SCALE_MAX: f64 = SIZE_SCALE_MIN + 1.0;
/// Damping reaches this one-pole coefficient at full damping.
pub(super) const DAMPING_MAX_COEF: f32 = 0.9;
