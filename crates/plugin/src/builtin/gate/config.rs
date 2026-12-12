//! Gate constants.

/// Registry id.
pub const GATE_ID: &str = "openstudio.gate";
/// Menu name.
pub(super) const NAME: &str = "Gate";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const THRESHOLD: u32 = 0;
pub(super) const ATTACK: u32 = 1;
pub(super) const HOLD: u32 = 2;
pub(super) const RELEASE: u32 = 3;
pub(super) const RANGE: u32 = 4;
pub(super) const HYSTERESIS: u32 = 5;
pub(super) const LOOKAHEAD: u32 = 6;
pub(super) const SIDECHAIN: u32 = 7;

/// Parameter names.
pub(super) const THRESHOLD_NAME: &str = "Threshold";
pub(super) const ATTACK_NAME: &str = "Attack";
pub(super) const HOLD_NAME: &str = "Hold";
pub(super) const RELEASE_NAME: &str = "Release";
pub(super) const RANGE_NAME: &str = "Range";
pub(super) const HYSTERESIS_NAME: &str = "Hysteresis";
pub(super) const LOOKAHEAD_NAME: &str = "Lookahead";
pub(super) const SIDECHAIN_NAME: &str = "Sidechain";

/// What opens the gate: the effect's own input, or the sidechain sends into
/// its mixer track. Index 0 keeps old projects as they were.
pub(super) const SIDECHAIN_LABELS: &[&str] = &["Internal", "External"];
/// Index of the external (sidechain) source in `SIDECHAIN_LABELS`.
pub(super) const SIDECHAIN_EXTERNAL: usize = 1;

/// Ranges and defaults.
pub(super) const THRESHOLD_RANGE: (f64, f64) = (-80.0, 0.0);
pub(super) const THRESHOLD_DEFAULT: f64 = -45.0;
pub(super) const ATTACK_RANGE: (f64, f64) = (0.1, 100.0);
pub(super) const ATTACK_DEFAULT: f64 = 0.5;
pub(super) const HOLD_RANGE: (f64, f64) = (0.0, 500.0);
pub(super) const HOLD_DEFAULT: f64 = 20.0;
pub(super) const RELEASE_RANGE: (f64, f64) = (5.0, 2_000.0);
pub(super) const RELEASE_DEFAULT: f64 = 150.0;
pub(super) const RANGE_RANGE: (f64, f64) = (-80.0, 0.0);
pub(super) const RANGE_DEFAULT: f64 = -80.0;
pub(super) const HYSTERESIS_RANGE: (f64, f64) = (0.0, 12.0);
pub(super) const HYSTERESIS_DEFAULT: f64 = 3.0;
pub(super) const LOOKAHEAD_RANGE: (f64, f64) = (0.0, 10.0);
pub(super) const LOOKAHEAD_DEFAULT: f64 = 0.0;

/// How fast the level detector falls, so a cycle of a low note does not
/// chatter the gate.
pub(super) const DETECTOR_RELEASE_MS: f64 = 5.0;
