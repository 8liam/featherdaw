//! Writing `.osp` files.

use std::path::Path;

use studio_core::Project;

use crate::error::ProjectError;

/// Writes a project atomically.
pub fn save_project(_project: &Project, _path: &Path) -> Result<(), ProjectError> {
    // STUB(D): write a temp file then rename.
    Err(ProjectError::NotImplemented)
}
