//! Multiband dynamics constants.

use crate::builtin::dynamics_kit::{MAX_BANDS, MAX_CROSSOVERS};

/// Registry id.
pub const MULTIBAND_ID: &str = "openstudio.multiband";
/// Menu name.
pub(super) const NAME: &str = "Multiband Dynamics";

/// Global parameter ids. Saved in projects: never renumber.
pub(super) const INPUT: u32 = 0;
pub(super) const BANDS: u32 = 1;
/// Crossover `k` has id `CROSSOVER_BASE + k`.
pub(super) const CROSSOVER_BASE: u32 = 2;
pub(super) const LOOKAHEAD: u32 = 6;
pub(super) const CEILING: u32 = 7;
pub(super) const RELEASE: u32 = 8;

/// Band parameter `p` of band `b` has id `BAND_BASE + b * BAND_STRIDE + p`.
pub(super) const BAND_BASE: u32 = 100;
pub(super) const BAND_STRIDE: u32 = 10;
pub(super) const BAND_THRESHOLD: u32 = 0;
pub(super) const BAND_RATIO: u32 = 1;
pub(super) const BAND_ATTACK: u32 = 2;
pub(super) const BAND_RELEASE: u32 = 3;
pub(super) const BAND_GAIN: u32 = 4;
pub(super) const BAND_LIMIT: u32 = 5;
/// Parameters per band.
pub(super) const BAND_PARAMS: u32 = 6;

/// Global parameter names.
pub(super) const INPUT_NAME: &str = "Input";
pub(super) const BANDS_NAME: &str = "Bands";
pub(super) const CROSSOVER_NAMES: [&str; MAX_CROSSOVERS] =
    ["Crossover 1", "Crossover 2", "Crossover 3", "Crossover 4"];
pub(super) const LOOKAHEAD_NAME: &str = "Lookahead";
pub(super) const CEILING_NAME: &str = "Ceiling";
pub(super) const RELEASE_NAME: &str = "Limiter Release";

/// Band parameter names, indexed by band then parameter.
pub(super) const BAND_NAMES: [[&str; BAND_PARAMS as usize]; MAX_BANDS] = [
    [
        "Band 1 Threshold",
        "Band 1 Ratio",
        "Band 1 Attack",
        "Band 1 Release",
        "Band 1 Gain",
        "Band 1 Limit",
    ],
    [
        "Band 2 Threshold",
        "Band 2 Ratio",
        "Band 2 Attack",
        "Band 2 Release",
        "Band 2 Gain",
        "Band 2 Limit",
    ],
    [
        "Band 3 Threshold",
        "Band 3 Ratio",
        "Band 3 Attack",
        "Band 3 Release",
        "Band 3 Gain",
        "Band 3 Limit",
    ],
    [
        "Band 4 Threshold",
        "Band 4 Ratio",
        "Band 4 Attack",
        "Band 4 Release",
        "Band 4 Gain",
        "Band 4 Limit",
    ],
    [
        "Band 5 Threshold",
        "Band 5 Ratio",
        "Band 5 Attack",
        "Band 5 Release",
        "Band 5 Gain",
        "Band 5 Limit",
    ],
];

/// Ranges and defaults.
pub(super) const INPUT_RANGE: (f64, f64) = (-12.0, 24.0);
pub(super) const INPUT_DEFAULT: f64 = 0.0;
pub(super) const BANDS_RANGE: (f64, f64) = (3.0, MAX_BANDS as f64);
pub(super) const BANDS_DEFAULT: f64 = 3.0;
pub(super) const CROSSOVER_RANGE: (f64, f64) = (20.0, 18_000.0);
pub(super) const CROSSOVER_DEFAULTS: [f64; MAX_CROSSOVERS] = [150.0, 2_500.0, 6_000.0, 12_000.0];
pub(super) const LOOKAHEAD_RANGE: (f64, f64) = (0.0, 10.0);
pub(super) const LOOKAHEAD_DEFAULT: f64 = 2.0;
pub(super) const CEILING_RANGE: (f64, f64) = (-12.0, 0.0);
pub(super) const CEILING_DEFAULT: f64 = -0.3;
pub(super) const RELEASE_RANGE: (f64, f64) = (1.0, 1_000.0);
pub(super) const RELEASE_DEFAULT: f64 = 80.0;

pub(super) const THRESHOLD_RANGE: (f64, f64) = (-60.0, 0.0);
pub(super) const THRESHOLD_DEFAULT: f64 = -12.0;
pub(super) const RATIO_RANGE: (f64, f64) = (1.0, 20.0);
pub(super) const RATIO_DEFAULT: f64 = 3.0;
pub(super) const ATTACK_RANGE: (f64, f64) = (0.1, 200.0);
pub(super) const ATTACK_DEFAULT: f64 = 10.0;
pub(super) const BAND_RELEASE_RANGE: (f64, f64) = (5.0, 2_000.0);
pub(super) const BAND_RELEASE_DEFAULT: f64 = 150.0;
pub(super) const GAIN_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const GAIN_DEFAULT: f64 = 0.0;
pub(super) const LIMIT_DEFAULT: bool = false;

/// Fixed lookahead of the output limiter, in ms.
pub(super) const LIMITER_LOOKAHEAD_MS: f64 = 1.5;
