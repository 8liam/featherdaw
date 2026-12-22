//! Reading `.osp` files.

use std::fs;
use std::path::Path;

use serde::Deserialize;
use studio_core::{PROJECT_FORMAT_VERSION, Project};
use studio_library::packs;

use super::refs::map_file_refs;
use super::{migrate::migrate, resolve::resolve, save::project_directory};
use crate::error::ProjectError;
use crate::types::LoadedProject;

mod validate;

pub(crate) use validate::keep_live_pitch_edits;
pub(crate) use validate::validate as validate_project;

#[derive(Deserialize)]
struct Header {
    format_version: u32,
}

/// Reads a project, migrating older format versions.
pub fn load_project(path: &Path) -> Result<LoadedProject, ProjectError> {
    let bytes = fs::read(path).map_err(|source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let json_error = |source| ProjectError::Json {
        path: path.to_path_buf(),
        source,
    };
    // A current file parses in one pass. Only a file that does not read as
    // the current layout pays for a second pass to find its version.
    let parsed = serde_json::from_slice::<Project>(&bytes);
    let version = match &parsed {
        Ok(project) => project.format_version,
        Err(_) => {
            serde_json::from_slice::<Header>(&bytes)
                .map_err(json_error)?
                .format_version
        }
    };
    let mut project = match version.cmp(&PROJECT_FORMAT_VERSION) {
        std::cmp::Ordering::Greater => {
            return Err(ProjectError::NewerFormat {
                found: version,
                supported: PROJECT_FORMAT_VERSION,
            });
        }
        std::cmp::Ordering::Less => migrate(version, &bytes, path)?,
        std::cmp::Ordering::Equal => parsed.map_err(json_error)?,
    };
    validate::validate(&mut project)?;
    keep_live_pitch_edits(&mut project);
    let directory = project_directory(path)?;
    for sample in &mut project.samples {
        if packs::relative_reference(&sample.path).is_none() && sample.path.is_relative() {
            sample.path = directory.join(&sample.path);
        }
    }
    // Blob paths saved relative, as in an extracted package, are relative
    // to the project file too.
    map_file_refs(&mut project, |path, _| {
        path.is_relative().then(|| directory.join(path))
    });
    let missing_samples = resolve(&mut project, &directory, &[]);
    Ok(LoadedProject {
        project,
        missing_samples,
    })
}

impl LoadedProject {
    /// Checks the project folder and library roots for sample files that moved.
    pub fn resolve_samples(
        &mut self,
        path: &Path,
        roots: &[std::path::PathBuf],
    ) -> Result<(), ProjectError> {
        let directory = project_directory(path)?;
        self.missing_samples = resolve(&mut self.project, &directory, roots);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
