//! Compressor constants.

/// Registry id.
pub const COMPRESSOR_ID: &str = "openstudio.compressor";
/// Menu name.
pub(super) const NAME: &str = "Compressor";

/// Parameter ids. Saved in projects: never renumber.
pub(super) const THRESHOLD: u32 = 0;
pub(super) const RATIO: u32 = 1;
pub(super) const ATTACK: u32 = 2;
pub(super) const RELEASE: u32 = 3;
pub(super) const KNEE: u32 = 4;
pub(super) const MAKEUP: u32 = 5;
pub(super) const LOOKAHEAD: u32 = 6;
pub(super) const SIDECHAIN: u32 = 7;

/// Parameter names.
pub(super) const THRESHOLD_NAME: &str = "Threshold";
pub(super) const RATIO_NAME: &str = "Ratio";
pub(super) const ATTACK_NAME: &str = "Attack";
pub(super) const RELEASE_NAME: &str = "Release";
pub(super) const KNEE_NAME: &str = "Knee";
pub(super) const MAKEUP_NAME: &str = "Makeup";
pub(super) const LOOKAHEAD_NAME: &str = "Lookahead";
pub(super) const SIDECHAIN_NAME: &str = "Sidechain";

/// What the level detector listens to: the effect's own input, or the
/// sidechain sends into its mixer track. Index 0 keeps old projects as they were.
pub(super) const SIDECHAIN_LABELS: &[&str] = &["Internal", "External"];
/// Index of the external (sidechain) source in `SIDECHAIN_LABELS`.
pub(super) const SIDECHAIN_EXTERNAL: usize = 1;

/// Ranges and defaults.
pub(super) const THRESHOLD_RANGE: (f64, f64) = (-60.0, 0.0);
pub(super) const THRESHOLD_DEFAULT: f64 = -18.0;
pub(super) const RATIO_RANGE: (f64, f64) = (1.0, 20.0);
pub(super) const RATIO_DEFAULT: f64 = 4.0;
pub(super) const ATTACK_RANGE: (f64, f64) = (0.1, 200.0);
pub(super) const ATTACK_DEFAULT: f64 = 10.0;
pub(super) const RELEASE_RANGE: (f64, f64) = (5.0, 2_000.0);
pub(super) const RELEASE_DEFAULT: f64 = 120.0;
pub(super) const KNEE_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const KNEE_DEFAULT: f64 = 6.0;
pub(super) const MAKEUP_RANGE: (f64, f64) = (0.0, 24.0);
pub(super) const MAKEUP_DEFAULT: f64 = 0.0;
pub(super) const LOOKAHEAD_RANGE: (f64, f64) = (0.0, 10.0);
pub(super) const LOOKAHEAD_DEFAULT: f64 = 0.0;
