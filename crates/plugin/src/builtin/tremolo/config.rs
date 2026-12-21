//! Tremolo constants.

/// Registry id.
pub const TREMOLO_ID: &str = "openstudio.tremolo";
/// Menu name.
pub(super) const NAME: &str = "Tremolo";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const MODE: u32 = 0;
pub(super) const SYNC: u32 = 1;
pub(super) const RATE: u32 = 2;
pub(super) const SHAPE: u32 = 3;
pub(super) const SMOOTH: u32 = 4;
pub(super) const DEPTH: u32 = 5;
pub(super) const PHASE: u32 = 6;
pub(super) const OUTPUT: u32 = 7;

/// Parameter names.
pub(super) const MODE_NAME: &str = "Mode";
pub(super) const SYNC_NAME: &str = "Sync";
pub(super) const RATE_NAME: &str = "Rate";
pub(super) const SHAPE_NAME: &str = "Shape";
pub(super) const SMOOTH_NAME: &str = "Smooth";
pub(super) const DEPTH_NAME: &str = "Depth";
pub(super) const PHASE_NAME: &str = "Stereo phase";
pub(super) const OUTPUT_NAME: &str = "Output";

/// What the LFO moves.
pub(super) const MODE_LABELS: &[&str] = &["Tremolo", "Auto-pan"];
pub(super) const MODE_PAN: usize = 1;

/// LFO shapes.
pub(super) const SHAPE_LABELS: &[&str] = &["Sine", "Triangle", "Square", "S&H"];
pub(super) const SHAPE_SINE: usize = 0;
pub(super) const SHAPE_TRIANGLE: usize = 1;
pub(super) const SHAPE_SQUARE: usize = 2;
pub(super) const SHAPE_HOLD: usize = 3;

/// Index of 1/8 in the synced note choices.
pub(super) const SYNC_DEFAULT: usize = 6;

/// Ranges and defaults.
pub(super) const RATE_RANGE: (f64, f64) = (0.05, 20.0);
pub(super) const RATE_DEFAULT: f64 = 5.0;
pub(super) const SMOOTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SMOOTH_DEFAULT: f64 = 0.2;
pub(super) const DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DEPTH_DEFAULT: f64 = 0.6;
/// Right channel's LFO lead over the left, in cycles.
pub(super) const PHASE_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const PHASE_DEFAULT: f64 = 0.0;
pub(super) const OUTPUT_RANGE: (f64, f64) = (-12.0, 12.0);
pub(super) const OUTPUT_DEFAULT: f64 = 0.0;

/// Tempo assumed when the host gives none.
pub(super) const FALLBACK_TEMPO: f64 = 120.0;
/// The square's edges at full Smooth: each takes this share of the cycle.
pub(super) const SQUARE_EDGE: f64 = 0.25;
/// Sample-and-hold glide time at full Smooth, as a share of the cycle.
pub(super) const HOLD_GLIDE: f64 = 0.5;
/// Gain glide that every shape gets, so hard edges do not click, in ms.
pub(super) const DECLICK_MS: f64 = 1.0;
/// Gain and glide state below this is zeroed after each block.
pub(super) const GAIN_FLOOR: f64 = 1.0e-20;
/// Seed of the sample-and-hold random values.
pub(super) const HOLD_SEED: u32 = 0x2545_F491;
/// Values the editor's sample-and-hold picture steps through, one a cycle.
pub(super) const PREVIEW_HOLDS: [f64; 2] = [0.6, -0.5];
/// Cycles in the editor's picture, and points in it.
pub(super) const PREVIEW_CYCLES: usize = 2;
pub(super) const CURVE_POINTS: usize = 192;
