//! Reading `.osp` files.

use std::path::Path;

use crate::error::ProjectError;
use crate::types::LoadedProject;

/// Reads a project, migrating older format versions.
pub fn load_project(_path: &Path) -> Result<LoadedProject, ProjectError> {
    // STUB(D): parse, check the version and report missing samples.
    Err(ProjectError::NotImplemented)
}
