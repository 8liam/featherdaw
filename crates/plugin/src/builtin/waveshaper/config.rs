//! Waveshaper constants.

/// Registry id.
pub const WAVESHAPER_ID: &str = "openstudio.waveshaper";
/// Menu name.
pub(super) const NAME: &str = "Waveshaper";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const CURVE: u32 = 0;
pub(super) const DRIVE: u32 = 1;
pub(super) const OVERSAMPLE: u32 = 2;
pub(super) const DC_FILTER: u32 = 3;
pub(super) const OUTPUT: u32 = 4;
pub(super) const MIX: u32 = 5;
/// The custom curve's points, `POINTS` ids from here.
pub(super) const FIRST_POINT: u32 = 6;

/// Parameter names.
pub(super) const CURVE_NAME: &str = "Curve";
pub(super) const DRIVE_NAME: &str = "Drive";
pub(super) const OVERSAMPLE_NAME: &str = "Oversample";
pub(super) const DC_FILTER_NAME: &str = "DC filter";
pub(super) const OUTPUT_NAME: &str = "Output";
pub(super) const MIX_NAME: &str = "Mix";
/// Point names, from the most negative input to the most positive.
pub(super) const POINT_NAMES: [&str; POINTS] = [
    "Point -1",
    "Point -0.75",
    "Point -0.5",
    "Point -0.25",
    "Point 0",
    "Point 0.25",
    "Point 0.5",
    "Point 0.75",
    "Point 1",
];

/// Curve labels, in value order.
pub(super) const CURVE_LABELS: [&str; 8] = [
    "Line", "Velvet", "Bite", "Fold", "Stairs", "Lean", "Mirror", "Drawn",
];
pub(super) const LINE: u32 = 0;
pub(super) const VELVET: u32 = 1;
pub(super) const BITE: u32 = 2;
pub(super) const FOLD: u32 = 3;
pub(super) const STAIRS: u32 = 4;
pub(super) const LEAN: u32 = 5;
pub(super) const MIRROR: u32 = 6;
pub(super) const DRAWN: u32 = 7;
pub(super) const CURVE_DEFAULT: usize = VELVET as usize;

/// Oversampling labels and factors, in value order.
pub(super) const OVERSAMPLE_LABELS: [&str; 3] = ["Off", "2x", "4x"];
pub(super) const OVERSAMPLE_FACTORS: [usize; 3] = [1, 2, 4];
pub(super) const OVERSAMPLE_DEFAULT: usize = 1;
pub(super) const MAX_FACTOR: usize = 4;

/// Ranges and defaults.
pub(super) const DRIVE_RANGE: (f64, f64) = (-12.0, 36.0);
pub(super) const DRIVE_DEFAULT: f64 = 6.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-24.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 1.0;
pub(super) const POINT_RANGE: (f64, f64) = (-1.0, 1.0);

/// Custom curve points, evenly spaced over -1..1 of input.
pub const POINTS: usize = 9;
/// Entries of the transfer table over -1..1 of input.
pub(super) const TABLE_SIZE: usize = 1_025;

/// Curve shapes.
pub(super) const VELVET_KNEE: f64 = 2.5;
pub(super) const BITE_POWER: i32 = 3;
pub(super) const FOLD_TURNS: f64 = 1.5;
pub(super) const STAIRS_STEPS: f64 = 4.0;
pub(super) const LEAN_KNEE: f64 = 3.0;
pub(super) const LEAN_FLOOR: f64 = 0.6;

/// Oversampling filters: cutoff as a share of the base rate, and the Q of the
/// two sections of a 4th-order Butterworth.
pub(super) const OVERSAMPLE_CUTOFF_RATIO: f64 = 0.45;
pub(super) const OVERSAMPLE_Q: [f64; 2] = [0.5412, 1.3066];
