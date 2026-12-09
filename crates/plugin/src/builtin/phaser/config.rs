//! Phaser constants.

/// Registry id.
pub const PHASER_ID: &str = "openstudio.phaser";
/// Menu name.
pub(super) const NAME: &str = "Phaser";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const RATE: u32 = 0;
pub(super) const DEPTH: u32 = 1;
pub(super) const CENTRE: u32 = 2;
pub(super) const FEEDBACK: u32 = 3;
pub(super) const STAGES: u32 = 4;
pub(super) const SPREAD: u32 = 5;
pub(super) const MIX: u32 = 6;

/// Parameter names.
pub(super) const RATE_NAME: &str = "Rate";
pub(super) const DEPTH_NAME: &str = "Depth";
pub(super) const CENTRE_NAME: &str = "Centre";
pub(super) const FEEDBACK_NAME: &str = "Feedback";
pub(super) const STAGES_NAME: &str = "Stages";
pub(super) const SPREAD_NAME: &str = "Spread";
pub(super) const MIX_NAME: &str = "Mix";

/// Stage counts, in value order.
pub(super) const STAGE_COUNTS: [usize; 5] = [2, 4, 6, 8, 12];
pub(super) const STAGE_LABELS: [&str; 5] = ["2", "4", "6", "8", "12"];
pub(super) const STAGES_DEFAULT: usize = 1;
/// Most stages, for the state arrays.
pub(super) const MAX_STAGES: usize = 12;

/// Ranges and defaults.
pub(super) const RATE_RANGE: (f64, f64) = (0.02, 10.0);
pub(super) const RATE_DEFAULT: f64 = 0.4;
pub(super) const DEPTH_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const DEPTH_DEFAULT: f64 = 0.6;
pub(super) const CENTRE_RANGE: (f64, f64) = (100.0, 8_000.0);
pub(super) const CENTRE_DEFAULT: f64 = 800.0;
pub(super) const FEEDBACK_RANGE: (f64, f64) = (-0.9, 0.9);
pub(super) const FEEDBACK_DEFAULT: f64 = 0.4;
pub(super) const SPREAD_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const SPREAD_DEFAULT: f64 = 0.5;
pub(super) const MIX_RANGE: (f64, f64) = (0.0, 1.0);
pub(super) const MIX_DEFAULT: f64 = 0.5;

/// Octaves the sweep reaches either side of the centre at full depth.
pub(super) const MAX_SWEEP_OCTAVES: f32 = 2.0;
/// The right channel's LFO leads by this many cycles at full spread.
pub(super) const SPREAD_CYCLES: f32 = 0.5;
