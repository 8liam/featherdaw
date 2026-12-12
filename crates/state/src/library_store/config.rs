//! Library store constants.

use std::time::Duration;

pub(super) const SCAN_UPDATE_INTERVAL: Duration = Duration::from_millis(17);
pub(super) const SCAN_QUEUE_SIZE: usize = 4;
/// Most scan messages merged in one update, which bounds the UI thread's work per tick.
pub(super) const SCAN_MESSAGES_PER_UPDATE: usize = 16;
pub(super) const PACKS_ROOT: &str = "Packs";
pub(super) const PRESETS_ROOT: &str = "Presets";
pub(super) const USER_PRESETS_ROOT: &str = "User presets";
