//! Multiband dynamics constants.

use crate::builtin::dynamics_kit::{BAND_KNEE_DB, MAX_BANDS, MAX_CROSSOVERS};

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
pub(super) const OUTPUT: u32 = 9;
pub(super) const MIX: u32 = 10;
pub(super) const DEPTH: u32 = 11;
pub(super) const SIDECHAIN: u32 = 12;

/// Band parameter `p` of band `b` has id `BAND_BASE + b * BAND_STRIDE + p`
/// below `BAND_STRIDE`. The parameters added later count on from there and
/// live in a second block at `EXTRA_BASE`.
pub(super) const BAND_BASE: u32 = 100;
pub(super) const EXTRA_BASE: u32 = 200;
pub(super) const BAND_STRIDE: u32 = 10;
pub(super) const BAND_THRESHOLD: u32 = 0;
pub(super) const BAND_RATIO: u32 = 1;
pub(super) const BAND_ATTACK: u32 = 2;
pub(super) const BAND_RELEASE: u32 = 3;
pub(super) const BAND_GAIN: u32 = 4;
pub(super) const BAND_LIMIT: u32 = 5;
/// Parameters per band in the first block.
pub(super) const BAND_PARAMS: usize = 6;
pub(super) const BAND_KNEE: u32 = BAND_STRIDE;
pub(super) const BAND_UPWARD: u32 = BAND_STRIDE + 1;
pub(super) const BAND_UP_THRESHOLD: u32 = BAND_STRIDE + 2;
pub(super) const BAND_SOLO: u32 = BAND_STRIDE + 3;
pub(super) const BAND_BYPASS: u32 = BAND_STRIDE + 4;
/// Parameters per band in the second block.
pub(super) const EXTRA_PARAMS: usize = 5;

/// Global parameter names.
pub(super) const INPUT_NAME: &str = "Input";
pub(super) const BANDS_NAME: &str = "Bands";
pub(super) const CROSSOVER_NAMES: [&str; MAX_CROSSOVERS] =
    ["Crossover 1", "Crossover 2", "Crossover 3", "Crossover 4"];
pub(super) const LOOKAHEAD_NAME: &str = "Lookahead";
pub(super) const CEILING_NAME: &str = "Ceiling";
pub(super) const RELEASE_NAME: &str = "Limiter Release";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";
pub(super) const DEPTH_NAME: &str = "Depth";
pub(super) const SIDECHAIN_NAME: &str = "Sidechain";

/// What the detectors listen to: the effect's own input, or the sidechain
/// sends into its mixer track. Index 0 keeps old projects as they were.
pub(super) const SIDECHAIN_LABELS: &[&str] = &["Internal", "External"];
/// Index of the external (sidechain) source in `SIDECHAIN_LABELS`.
pub(super) const SIDECHAIN_EXTERNAL: usize = 1;

/// Names of the gain meters, one per band.
pub(super) const METER_LABELS: [&str; MAX_BANDS] =
    ["Band 1", "Band 2", "Band 3", "Band 4", "Band 5"];

/// Band parameter names, indexed by band then parameter.
pub(super) const BAND_NAMES: [[&str; BAND_PARAMS]; MAX_BANDS] = [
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

/// Names of the second block, indexed by band then parameter.
pub(super) const EXTRA_NAMES: [[&str; EXTRA_PARAMS]; MAX_BANDS] = [
    [
        "Band 1 Knee",
        "Band 1 Upward",
        "Band 1 Up Threshold",
        "Band 1 Solo",
        "Band 1 Bypass",
    ],
    [
        "Band 2 Knee",
        "Band 2 Upward",
        "Band 2 Up Threshold",
        "Band 2 Solo",
        "Band 2 Bypass",
    ],
    [
        "Band 3 Knee",
        "Band 3 Upward",
        "Band 3 Up Threshold",
        "Band 3 Solo",
        "Band 3 Bypass",
    ],
    [
        "Band 4 Knee",
        "Band 4 Upward",
        "Band 4 Up Threshold",
        "Band 4 Solo",
        "Band 4 Bypass",
    ],
    [
        "Band 5 Knee",
        "Band 5 Upward",
        "Band 5 Up Threshold",
        "Band 5 Solo",
        "Band 5 Bypass",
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
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 24.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
pub(super) const DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DEPTH_DEFAULT: f64 = 1.0;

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
pub(super) const KNEE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const KNEE_DEFAULT: f64 = BAND_KNEE_DB as f64;
pub(super) const UPWARD_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const UPWARD_DEFAULT: f64 = 0.0;
pub(super) const UP_THRESHOLD_DEFAULT: f64 = -36.0;
pub(super) const SOLO_DEFAULT: bool = false;
pub(super) const BYPASS_DEFAULT: bool = false;

/// Fixed lookahead of the output limiter, in ms.
pub(super) const LIMITER_LOOKAHEAD_MS: f64 = 1.5;
