//! User templates: project files in the templates folder of the config
//! directory, named by file stem.

use std::path::{Path, PathBuf};

use studio_core::Project;
use studio_utils::paths::config_dir;

use crate::config::{PROJECT_EXTENSION, TEMPLATE_NAME_MAX, TEMPLATES_DIR};
use crate::error::ProjectError;
use crate::io::{load_project, save_project};
use crate::types::LoadedProject;

const EMPTY: &str = "the name is empty";
const TOO_LONG: &str = "the name is longer than 64 characters";
const SEPARATOR: &str = "the name contains a path separator or a reserved character";
const DOT: &str = "the name starts with a dot";

/// The user templates folder, created if missing.
pub fn user_templates_dir() -> Result<PathBuf, ProjectError> {
    let dir = config_dir()?.join(TEMPLATES_DIR);
    std::fs::create_dir_all(&dir).map_err(|source| ProjectError::Io {
        path: dir.clone(),
        source,
    })?;
    Ok(dir)
}

/// Checks that `name` can be a file name in the templates folder.
pub fn check_template_name(name: &str) -> Result<(), ProjectError> {
    if name.trim().is_empty() {
        return Err(ProjectError::TemplateName(EMPTY));
    }
    if name.chars().count() > TEMPLATE_NAME_MAX {
        return Err(ProjectError::TemplateName(TOO_LONG));
    }
    let reserved = |c: char| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
    if name.chars().any(|c| reserved(c) || c.is_control()) {
        return Err(ProjectError::TemplateName(SEPARATOR));
    }
    if name.starts_with('.') {
        return Err(ProjectError::TemplateName(DOT));
    }
    Ok(())
}

fn template_path(dir: &Path, name: &str) -> PathBuf {
    dir.join(format!("{}.{PROJECT_EXTENSION}", name.trim()))
}

/// Names of the templates in `dir`, sorted. A missing folder has none.
pub fn list_user_templates(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| ext.eq_ignore_ascii_case(PROJECT_EXTENSION))
        })
        .filter_map(|path| path.file_stem()?.to_str().map(str::to_owned))
        .filter(|name| check_template_name(name).is_ok())
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// Saves `project` as the template `name` in `dir`, replacing one with the
/// same name. Returns the file.
pub fn save_user_template(
    project: &Project,
    dir: &Path,
    name: &str,
) -> Result<PathBuf, ProjectError> {
    check_template_name(name)?;
    std::fs::create_dir_all(dir).map_err(|source| ProjectError::Io {
        path: dir.to_path_buf(),
        source,
    })?;
    let path = template_path(dir, name);
    save_project(project, &path)?;
    Ok(path)
}

/// Reads the template `name` from `dir`.
pub fn load_user_template(dir: &Path, name: &str) -> Result<LoadedProject, ProjectError> {
    check_template_name(name)?;
    let path = template_path(dir, name);
    if !path.is_file() {
        return Err(ProjectError::TemplateNotFound(name.to_owned()));
    }
    load_project(&path)
}
