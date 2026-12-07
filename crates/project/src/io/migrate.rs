//! Format migrations.

use studio_core::Project;

use crate::error::ProjectError;

pub(super) fn migrate(version: u32, _bytes: &[u8]) -> Result<Project, ProjectError> {
    // Version 1 is the first released format.
    Err(ProjectError::UnsupportedFormat(version))
}
