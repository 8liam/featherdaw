//! Library store types.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gpui::{SharedString, Task};
use studio_library::{LibraryConfig, LibraryIndex, ScanBatch};

use crate::types::ScanProgress;

/// Owns the folder list and the scanned index.
pub struct LibraryStore {
    pub(super) config: LibraryConfig,
    pub(super) config_error: Option<SharedString>,
    pub(super) index: LibraryIndex,
    pub(super) progress: ScanProgress,
    pub(super) scan_error: Option<SharedString>,
    pub(super) revision: u64,
    pub(super) scan: Option<ScanJob>,
}

pub(super) enum ScanMessage {
    Batch(ScanBatch),
    FolderDone(Option<SharedString>),
}

pub(super) struct ScanJob {
    pub(super) cancelled: Arc<AtomicBool>,
    pub(super) _task: Task<()>,
}

impl Drop for ScanJob {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}
