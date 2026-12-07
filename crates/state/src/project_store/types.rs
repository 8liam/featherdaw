//! Project store types.

use std::path::PathBuf;

use studio_core::Project;
use studio_project::History;

/// Owns the project. Every change goes through `apply`.
pub struct ProjectStore {
    pub(crate) project: Project,
    pub(crate) history: History,
    pub(crate) dirty: bool,
    pub(crate) path: Option<PathBuf>,
}
