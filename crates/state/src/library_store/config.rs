//! Library store constants.

use std::time::Duration;

pub(super) const SCAN_UPDATE_INTERVAL: Duration = Duration::from_millis(17);
pub(super) const SCAN_QUEUE_SIZE: usize = 4;
pub(super) const PACKS_ROOT: &str = "Packs";
pub(super) const PRESETS_ROOT: &str = "Presets";
pub(super) const USER_PRESETS_ROOT: &str = "User presets";
