//! Constants for the helpers in this crate.

/// Level reported for silence, and the lowest value `linear_to_db` returns.
pub const MIN_DB: f32 = -100.0;
/// Decibels per factor of ten in amplitude.
pub const DB_PER_AMPLITUDE_DECADE: f32 = 20.0;

/// Environment variable that overrides the config directory.
pub const CONFIG_DIR_ENV: &str = "FEATHERDAW_CONFIG_DIR";
/// Environment variable that overrides the cache directory.
pub const CACHE_DIR_ENV: &str = "FEATHERDAW_CACHE_DIR";
/// Name prefix, followed by random characters, of the config directory tests use.
#[cfg(any(test, feature = "test-support"))]
pub const TEST_CONFIG_DIR_PREFIX: &str = "featherdaw-test-config-";
/// Folder created inside the platform config and cache directories.
pub const APP_DIR_NAME: &str = "featherdaw";
/// Config folder name up to 0.1.0-alpha.7, when the app was called openstudio.
pub const OLD_APP_DIR_NAME: &str = "openstudio";

/// Digits used for the bar number in the song position display.
pub const BAR_DIGITS: usize = 3;
/// Digits used for the step number in the song position display.
pub const STEP_DIGITS: usize = 2;
/// Digits used for the tick number in the song position display.
pub const TICK_DIGITS: usize = 2;
