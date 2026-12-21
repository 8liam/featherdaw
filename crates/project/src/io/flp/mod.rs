//! FL Studio project files (`.flp`): reading one into a new, untitled
//! FeatherDAW project.

mod automation;
pub mod config;
mod convert;
mod factory;
mod parse;
mod plugin_config;
mod plugins;
mod read;
mod types;

use std::fs;
use std::path::{Path, PathBuf};

pub use types::{FlpError, FlpImport};

use crate::error::ProjectError;

/// Whether `path` names an FL Studio project by its extension.
pub fn is_flp_file(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(config::FLP_EXTENSION))
}

/// Reads the FL Studio project at `path` into a new project. Samples are
/// looked for relative to the file's folder and, for FL's factory samples,
/// in an FL install on this computer. Factory samples still missing play
/// a bundled stand-in. What does not carry over is listed in the warnings.
pub fn import_flp(path: &Path) -> Result<FlpImport, ProjectError> {
    import_flp_with_library(path, &[])
}

/// Like `import_flp`, but samples not found beside the file are also looked
/// for in the library folders `library`, before any factory sample gets a
/// stand-in.
pub fn import_flp_with_library(
    path: &Path,
    library: &[PathBuf],
) -> Result<FlpImport, ProjectError> {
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
    let (mut imported, factory) =
        import_parts(&bytes, &folder, stem, &factory::install_roots()).map_err(flp_error)?;
    if !imported.missing_samples.is_empty() && !library.is_empty() {
        imported.missing_samples = crate::resolve_missing_samples(&mut imported.project, library);
    }
    factory::apply_stand_ins(&mut imported, &factory);
    crate::io::load::validate_project(&mut imported.project)?;
    Ok(imported)
}

/// Reads FL Studio project bytes. Never panics, whatever the bytes.
pub fn import_flp_bytes(bytes: &[u8], folder: &Path, name: &str) -> Result<FlpImport, FlpError> {
    import_flp_bytes_in(bytes, folder, name, &factory::install_roots())
}

/// `import_flp_bytes` with the FL installs to look in given.
fn import_flp_bytes_in(
    bytes: &[u8],
    folder: &Path,
    name: &str,
    fl_roots: &[PathBuf],
) -> Result<FlpImport, FlpError> {
    let (mut imported, factory) = import_parts(bytes, folder, name, fl_roots)?;
    factory::apply_stand_ins(&mut imported, &factory);
    Ok(imported)
}

/// The converted project and the factory samples it could not find.
fn import_parts(
    bytes: &[u8],
    folder: &Path,
    name: &str,
    fl_roots: &[PathBuf],
) -> Result<(FlpImport, Vec<factory::FactorySample>), FlpError> {
    let raw = read::read_events(bytes)?;
    let parsed = parse::parse(&raw);
    Ok(convert::convert(&parsed, folder, name, fl_roots))
}

#[cfg(test)]
mod tests;
