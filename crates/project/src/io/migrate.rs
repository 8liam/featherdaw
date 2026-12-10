//! Format migrations.

use std::path::Path;

use studio_core::{PROJECT_FORMAT_VERSION, Project};

use crate::error::ProjectError;

/// Reads a file written in an older format version.
pub(super) fn migrate(version: u32, bytes: &[u8], path: &Path) -> Result<Project, ProjectError> {
    match version {
        // Version 2 added instrument channels and mixer effect slots,
        // version 3 added automation envelopes and automation clips, and
        // version 4 added mixer sends. None of them exists in an older file
        // and all default to absent, so the file reads as the current version
        // unchanged.
        1..=3 => {
            let mut project: Project =
                serde_json::from_slice(bytes).map_err(|source| ProjectError::Json {
                    path: path.to_path_buf(),
                    source,
                })?;
            project.format_version = PROJECT_FORMAT_VERSION;
            Ok(project)
        }
        _ => Err(ProjectError::UnsupportedFormat(version)),
    }
}
