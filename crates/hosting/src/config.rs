//! Scanning constants.

use std::time::Duration;

/// Flag that turns the app binary into a one-plugin scanner.
pub const SCAN_FLAG: &str = "--scan-plugin";
/// How long one plugin file may take to scan.
pub const SCAN_TIMEOUT: Duration = Duration::from_secs(30);
/// How often a scan child is checked for exit.
pub(crate) const SCAN_POLL: Duration = Duration::from_millis(20);
/// Cache file name inside the config directory.
pub(crate) const CACHE_FILE: &str = "plugin-cache.json";
/// Bump when the cache layout changes; older caches are ignored.
pub(crate) const CACHE_VERSION: u32 = 1;
/// Exit code of a scan child that could not write its result.
pub(crate) const CHILD_FAILED: u8 = 2;
