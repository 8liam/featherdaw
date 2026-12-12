//! Project store types.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use studio_core::Project;
use studio_project::History;

/// Owns the project. Every change goes through `apply`.
pub struct ProjectStore {
    pub(crate) project: Project,
    pub(crate) history: History,
    pub(crate) dirty: bool,
    pub(crate) path: Option<PathBuf>,
    pub(crate) files: FileOperations,
    /// The controller target moving now, when its last change was, and the
    /// undo depth right after its first change, so one controller movement
    /// is one undo step.
    pub(crate) controller_burst: Option<(studio_core::AutomationTarget, std::time::Instant, usize)>,
}

#[derive(Default)]
pub(crate) struct FileOperations {
    pub revision: u64,
    pub document: u64,
    pub request: u64,
    pub latest_open: u64,
    pub latest_save: u64,
    pub written: Arc<Mutex<HashMap<PathBuf, u64>>>,
}
