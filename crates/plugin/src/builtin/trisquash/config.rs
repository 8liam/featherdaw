//! Tri-Squash constants.

/// Registry id.
pub const TRISQUASH_ID: &str = "openstudio.trisquash";
/// Menu name.
pub(super) const NAME: &str = "Tri-Squash";

/// Bands: low, mid and high.
pub(super) const BANDS: usize = 3;

/// Global parameter ids. Saved in projects: never renumber.
pub(super) const INPUT: u32 = 0;
pub(super) const OUTPUT: u32 = 1;
pub(super) const MIX: u32 = 2;
pub(super) const DEPTH: u32 = 3;
pub(super) const TIME: u32 = 4;
pub(super) const CROSSOVER_LOW: u32 = 5;
pub(super) const CROSSOVER_HIGH: u32 = 6;

/// Band parameter `p` of band `b` has id `BAND_BASE + b * BAND_STRIDE + p`.
/// Saved in projects: never renumber.
pub(super) const BAND_BASE: u32 = 100;
pub(super) const BAND_STRIDE: u32 = 10;
pub(super) const BAND_DOWN_THRESHOLD: u32 = 0;
pub(super) const BAND_DOWN_RATIO: u32 = 1;
pub(super) const BAND_UP_THRESHOLD: u32 = 2;
pub(super) const BAND_UP_RATIO: u32 = 3;
pub(super) const BAND_GAIN: u32 = 4;
/// Parameters per band.
pub(super) const BAND_PARAMS: usize = 5;

/// Global parameter names.
pub(super) const INPUT_NAME: &str = "Input";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const DEPTH_NAME: &str = "Depth";
pub(super) const TIME_NAME: &str = "Time";
pub(super) const CROSSOVER_LOW_NAME: &str = "Low Crossover";
pub(super) const CROSSOVER_HIGH_NAME: &str = "High Crossover";

/// Band parameter names, indexed by band then parameter.
pub(super) const BAND_NAMES: [[&str; BAND_PARAMS]; BANDS] = [
    [
        "Low Down Threshold",
        "Low Down Ratio",
        "Low Up Threshold",
        "Low Up Ratio",
        "Low Gain",
    ],
    [
        "Mid Down Threshold",
        "Mid Down Ratio",
        "Mid Up Threshold",
        "Mid Up Ratio",
        "Mid Gain",
    ],
    [
        "High Down Threshold",
        "High Down Ratio",
        "High Up Threshold",
        "High Up Ratio",
        "High Gain",
    ],
];

/// Ranges and defaults.
pub(super) const GAIN_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const IO_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
pub(super) const DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DEPTH_DEFAULT: f64 = 0.5;
pub(super) const TIME_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const TIME_DEFAULT: f64 = 0.5;
pub(super) const CROSSOVER_LOW_RANGE: (f64, f64) = (60.0, 500.0);
pub(super) const CROSSOVER_LOW_DEFAULT: f64 = 88.0;
pub(super) const CROSSOVER_HIGH_RANGE: (f64, f64) = (1_000.0, 8_000.0);
pub(super) const CROSSOVER_HIGH_DEFAULT: f64 = 2_500.0;

pub(super) const THRESHOLD_RANGE: (f64, f64) = (-60.0, 0.0);
pub(super) const DOWN_THRESHOLD_DEFAULT: f64 = -18.0;
pub(super) const UP_THRESHOLD_DEFAULT: f64 = -36.0;
pub(super) const RATIO_RANGE: (f64, f64) = (1.0, 40.0);
pub(super) const DOWN_RATIO_DEFAULT: f64 = 4.0;
pub(super) const UP_RATIO_DEFAULT: f64 = 3.0;
pub(super) const BAND_GAIN_DEFAULT: f64 = 0.0;

/// Attack and release of each band at Time 50%, in ms: slower lows,
/// faster highs.
pub(super) const ATTACK_MS: [f64; BANDS] = [47.8, 22.4, 13.5];
pub(super) const RELEASE_MS: [f64; BANDS] = [282.0, 282.0, 132.0];
/// Time maps 0..1 onto a multiplier of `TIME_SCALE_MIN * TIME_SCALE_SPAN^time`:
/// 0.2x at 0, 1x at 50%, 5x at 100%. Never 0 ms.
pub(super) const TIME_SCALE_MIN: f64 = 0.2;
pub(super) const TIME_SCALE_SPAN: f64 = 25.0;

/// Window of the RMS detector, in ms.
pub(super) const RMS_WINDOW_MS: f64 = 10.0;
/// Most an upward stage lifts a band, in dB.
pub(super) const MAX_UP_DB: f32 = 36.0;
/// Below this detector level the upward lift starts fading out, in dBFS,
/// so silence and noise floors are not pulled up.
pub(super) const UP_FLOOR_DB: f32 = -70.0;
/// Width of that fade, in dB. Below `UP_FLOOR_DB - UP_FADE_DB` there is no lift.
pub(super) const UP_FADE_DB: f32 = 10.0;
