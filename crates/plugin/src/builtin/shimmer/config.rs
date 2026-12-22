//! Shimmer constants.

/// Registry id.
pub const SHIMMER_ID: &str = "openstudio.shimmer";
/// Menu name.
pub(super) const NAME: &str = "Shimmer";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const SIZE: u32 = 0;
pub(super) const DECAY: u32 = 1;
pub(super) const PITCH: u32 = 2;
pub(super) const AMOUNT: u32 = 3;
pub(super) const FREEZE: u32 = 4;
pub(super) const MODULATION: u32 = 5;
pub(super) const DAMPING: u32 = 6;
pub(super) const MIX: u32 = 7;

/// Parameter names.
pub(super) const SIZE_NAME: &str = "Size";
pub(super) const DECAY_NAME: &str = "Decay";
pub(super) const PITCH_NAME: &str = "Pitch";
pub(super) const AMOUNT_NAME: &str = "Amount";
pub(super) const FREEZE_NAME: &str = "Freeze";
pub(super) const MODULATION_NAME: &str = "Modulation";
pub(super) const DAMPING_NAME: &str = "Damping";
pub(super) const MIX_NAME: &str = "Mix";

/// Ranges and defaults.
pub(super) const SIZE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SIZE_DEFAULT: f64 = 0.7;
pub(super) const DECAY_RANGE: (f64, f64) = (500.0, 30_000.0);
pub(super) const DECAY_DEFAULT: f64 = 6_000.0;
/// Shift intervals: labels and semitones.
pub(super) const PITCH_LABELS: [&str; 4] = ["+12", "+7", "+5", "-12"];
pub(super) const PITCH_SEMITONES: [f64; 4] = [12.0, 7.0, 5.0, -12.0];
pub(super) const PITCH_DEFAULT: usize = 0;
pub(super) const AMOUNT_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const AMOUNT_DEFAULT: f64 = 0.5;
pub(super) const MODULATION_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MODULATION_DEFAULT: f64 = 0.4;
pub(super) const DAMPING_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DAMPING_DEFAULT: f64 = 0.3;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.4;

/// Lines of the hall's feedback delay network.
pub(super) const LINES: usize = 8;
/// Line lengths at size 0.5, in ms. Spread so no two share a common
/// factor in frames at usual rates.
pub(super) const LINE_MS: [f64; LINES] = [53.3, 61.7, 70.1, 79.3, 88.9, 97.1, 107.3, 117.7];
/// Size 0 and 1 scale the lines by `SIZE_SCALE_MIN` and
/// `SIZE_SCALE_MIN + 1`, around their lengths at size 0.5.
pub(super) const SIZE_SCALE_MIN: f64 = 0.5;
pub(super) const SIZE_SCALE_MAX: f64 = SIZE_SCALE_MIN + 1.0;
/// Input diffusers per side: lengths in ms and gain.
pub(super) const DIFFUSER_MS: [[f64; 4]; 2] = [[4.7, 3.6, 12.7, 9.3], [5.3, 3.1, 11.9, 8.7]];
pub(super) const DIFFUSER_GAIN: f32 = 0.7;
/// Line swing in ms at full modulation, and its rate.
pub(super) const SWING_MS: f64 = 1.6;
pub(super) const SWING_HZ: f64 = 0.5;
/// Extra room per line for the swing and the interpolation, in ms.
pub(super) const SWING_ROOM_MS: f64 = SWING_MS + 1.0;
/// Damping reaches this one-pole coefficient at full damping.
pub(super) const DAMPING_MAX_COEF: f32 = 0.8;
/// Scale of an 8-point Hadamard mix that keeps it lossless.
pub(super) const MIX_SCALE: f32 = 0.353_553_38;
/// Gain of the wet sum of each side's four lines.
pub(super) const OUTPUT_GAIN: f32 = 0.5;

/// Grain window of the shifter, in ms.
pub(super) const WINDOW_MS: f64 = 80.0;
/// Extra frames in each shifter history past the window.
pub(super) const WINDOW_ROOM: usize = 4;
/// Gain of the shifted return at full amount. The soft clip after the
/// shift is a backstop.
pub(super) const RETURN_GAIN: f32 = 0.7;
/// Band the return keeps. Shifted energy leaves the loop past these, so
/// it cannot circle forever.
pub(super) const RETURN_HIGH_PASS_HZ: f64 = 150.0;
pub(super) const RETURN_LOW_PASS_HZ: f64 = 7_000.0;
pub(super) const RETURN_Q: f64 = 0.707;
pub(super) const SEMITONES_PER_OCTAVE: f64 = 12.0;
/// Filter state below this is zeroed after each block.
pub(super) const FILTER_FLOOR: f32 = 1.0e-20;

/// Editor picture: steps of the shifted tail it stacks, and how far each
/// step sits below the one before, in dB at full amount.
pub(super) const PICTURE_STEPS: usize = 4;
pub(super) const PICTURE_STEP_DB: f64 = 6.0;
