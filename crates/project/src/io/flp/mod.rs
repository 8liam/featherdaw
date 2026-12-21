//! FL Studio project files (`.flp`): reading one into a new, untitled
//! FeatherDAW project.

mod automation;
pub mod config;
mod convert;
mod parse;
mod plugin_config;
mod plugins;
mod read;
mod types;

use std::fs;
use std::path::Path;

pub use types::{FlpError, FlpImport};

use crate::error::ProjectError;

/// Whether `path` names an FL Studio project by its extension.
pub fn is_flp_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(config::FLP_EXTENSION))
}

/// Reads the FL Studio project at `path` into a new project. Samples are
/// looked for relative to the file's folder. What does not carry over is
/// listed in the warnings.
pub fn import_flp(path: &Path) -> Result<FlpImport, ProjectError> {
    let bytes = fs::read(path).map_err(|source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let folder = path.parent().unwrap_or_else(|| Path::new("."));
    let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or_default();
    let flp_error = |source| ProjectError::Flp {
        path: path.to_path_buf(),
        source,
    };
    let mut imported = import_flp_bytes(&bytes, &folder, stem).map_err(flp_error)?;
    crate::io::load::validate_project(&mut imported.project)?;
    Ok(imported)
}

/// Reads FL Studio project bytes. Never panics, whatever the bytes.
pub fn import_flp_bytes(bytes: &[u8], folder: &Path, name: &str) -> Result<FlpImport, FlpError> {
    let raw = read::read_events(bytes)?;
    let parsed = parse::parse(&raw);
    Ok(convert::convert(&parsed, folder, name))
}

#[cfg(test)]
mod tests;
