//! Writing `.osp` files.

use std::fs::{self, File};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use studio_core::Project;

use crate::config::TEMP_SUFFIX;
use crate::error::ProjectError;

/// Writes a project atomically.
pub fn save_project(project: &Project, path: &Path) -> Result<(), ProjectError> {
    let mut snapshot = project.clone();
    let directory = project_directory(path)?;
    for sample in &mut snapshot.samples {
        sample.path = std::path::absolute(&sample.path).map_err(|source| ProjectError::Io {
            path: sample.path.clone(),
            source,
        })?;
        // The project directory is canonical, so compare against the canonical
        // sample folder too. Otherwise a symlink such as macOS /var gives a path
        // that climbs to the root.
        let canonical = sample
            .path
            .parent()
            .and_then(|folder| folder.canonicalize().ok())
            .zip(sample.path.file_name())
            .map(|(folder, name)| folder.join(name));
        sample.relative_path =
            relative_to(canonical.as_deref().unwrap_or(&sample.path), &directory);
    }
    write_json(path, &snapshot)
}

pub(crate) fn write_json(path: &Path, value: &impl Serialize) -> Result<(), ProjectError> {
    let mut name = path.as_os_str().to_owned();
    name.push(TEMP_SUFFIX);
    let temp = PathBuf::from(name);
    let io_error = |source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    };
    let bytes = serde_json::to_vec_pretty(value).map_err(|source| ProjectError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    // Exclusive creation keeps concurrent saves from truncating one another's output.
    let mut file = File::create_new(&temp).map_err(io_error)?;
    let result = file
        .write_all(&bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| fs::rename(&temp, path))
        .map_err(io_error);
    if result.is_err() {
        drop(file);
        if let Err(error) = fs::remove_file(&temp) {
            tracing::warn!(%error, path = %temp.display(), "could not remove temporary file");
        }
    }
    result
}

pub(super) fn project_directory(path: &Path) -> Result<PathBuf, ProjectError> {
    let folder = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    folder.canonicalize().map_err(|source| ProjectError::Io {
        path: folder.to_path_buf(),
        source,
    })
}

fn relative_to(path: &Path, directory: &Path) -> Option<PathBuf> {
    let mut target = path.components().peekable();
    let mut base = directory.components().peekable();
    while let (Some(left), Some(right)) = (target.peek(), base.peek()) {
        if left != right {
            break;
        }
        target.next();
        base.next();
    }
    let mut relative = PathBuf::new();
    for component in base {
        if matches!(component, Component::Prefix(_) | Component::RootDir) {
            return None;
        }
        relative.push("..");
    }
    relative.extend(target);
    Some(relative)
}
