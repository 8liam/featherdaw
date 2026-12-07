//! Library store constants.

use std::time::Duration;

pub(super) const SCAN_UPDATE_INTERVAL: Duration = Duration::from_millis(16);
pub(super) const SCAN_QUEUE_SIZE: usize = 4;
