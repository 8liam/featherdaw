//! Constants for the helpers in this crate.

/// Level reported for silence, and the lowest value `linear_to_db` returns.
pub const MIN_DB: f32 = -100.0;
/// Decibels per factor of ten in amplitude.
pub const DB_PER_AMPLITUDE_DECADE: f32 = 20.0;

/// Environment variable that overrides the config directory.
pub const CONFIG_DIR_ENV: &str = "OPENSTUDIO_CONFIG_DIR";
/// Environment variable that overrides the cache directory.
pub const CACHE_DIR_ENV: &str = "OPENSTUDIO_CACHE_DIR";
/// Folder created inside the platform config and cache directories.
pub const APP_DIR_NAME: &str = "openstudio";

/// Digits used for the bar number in the song position display.
pub const BAR_DIGITS: usize = 3;
/// Digits used for the step number in the song position display.
pub const STEP_DIGITS: usize = 2;
/// Digits used for the tick number in the song position display.
pub const TICK_DIGITS: usize = 2;
