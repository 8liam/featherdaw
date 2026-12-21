//! Zipped packages and templates. Shared by the headless session and the
//! app, so both check paths and names the same way.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use studio_core::Project;
use studio_project::config::PACKAGE_EXTENSION;
use studio_project::{BuiltinTemplate, load_user_template, save_user_template};

use studio_plugin::{ProcessorConfig, find_factory_preset};

use crate::command::{PresetChange, PresetSpec};
use crate::error::{ControlError, Invalid};
use crate::model::{TemplateSpec, TemplateView};
use crate::view::Response;

fn is_package(path: &Path) -> bool {
    path.is_absolute()
        && path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case(PACKAGE_EXTENSION))
}

/// Writes `project` and its files to the .zip at `path`.
pub fn export_package(project: &Project, path: PathBuf) -> Result<Response, ControlError> {
    if !is_package(&path) {
        return Err(Invalid::PackagePath(path).into());
    }
    let report = studio_project::export_package(project, &path)?;
    Ok(Response::PackageExported {
        path: report.path,
        files: report.files,
        missing: report.missing,
    })
}

/// Unpacks the .zip at `path` into `dir`, or into a folder named after the
/// zip beside it, and returns the project file to open.
pub fn unpack_package(path: &Path, dir: Option<&Path>) -> Result<PathBuf, ControlError> {
    if !is_package(path) {
        return Err(Invalid::PackagePath(path.to_path_buf()).into());
    }
    let folder = match dir {
        Some(dir) if !dir.is_absolute() => {
            return Err(Invalid::PackageFolder(dir.to_path_buf()).into());
        }
        Some(dir) => dir.to_path_buf(),
        None => path.with_extension(""),
    };
    Ok(studio_project::unpack_package(path, &folder)?)
}

/// Reads the FL Studio project at `path` into a new, untitled project, and
/// the reply that describes it.
pub fn import_flp(path: &Path) -> Result<(Project, Response), ControlError> {
    if !path.is_absolute() || !studio_project::is_flp_file(path) {
        return Err(Invalid::FlpPath(path.to_path_buf()).into());
    }
    let imported = studio_project::import_flp(path)?;
    let project = imported.project;
    let response = Response::FlpImported {
        path: path.to_path_buf(),
        channels: project.channels.len(),
        patterns: project.patterns.len(),
        clips: project.playlist.clips.len(),
        missing_samples: imported.missing_samples,
        warnings: imported.warnings,
    };
    Ok((project, response))
}

/// A new untitled project from `template`; user templates come from `dir`.
pub fn template_project(template: &TemplateSpec, dir: &Path) -> Result<Project, ControlError> {
    let mut project = match template {
        TemplateSpec::Builtin { name } => BuiltinTemplate::from(*name).project(),
        TemplateSpec::User { name } => load_user_template(dir, name)?.project,
    };
    project.meta.created_unix_secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    Ok(project)
}

/// Saves `project` as the user template `name` in `dir`.
pub fn save_template(
    project: &Project,
    dir: &Path,
    name: String,
) -> Result<Response, ControlError> {
    let path = save_user_template(project, dir, &name)?;
    Ok(Response::TemplateSaved { name, path })
}

/// The built-in templates and the user templates in `dir`.
pub fn list_templates(dir: &Path) -> Response {
    Response::Templates {
        builtin: BuiltinTemplate::ALL
            .into_iter()
            .map(|template| TemplateView {
                id: template.into(),
                name: template.name().to_owned(),
            })
            .collect(),
        user: studio_project::list_user_templates(dir),
    }
}

/// Saves `config` as the user preset `name` with `tags`.
pub fn save_user_preset(
    config: ProcessorConfig,
    name: &str,
    tags: &[String],
) -> Result<Response, ControlError> {
    let (path, preset) = studio_project::save_user_preset(config, name, tags)?;
    Ok(Response::PresetSaved {
        name: preset.name,
        path,
    })
}

/// Renames or deletes a user preset, or stars or unstars any preset.
pub fn edit_preset(preset: &PresetSpec, change: &PresetChange) -> Result<Response, ControlError> {
    match (preset, change) {
        (PresetSpec::File { path }, PresetChange::Rename { name }) => {
            let path = studio_project::rename_user_preset(path, name)?;
            Ok(Response::PresetSaved {
                name: name.trim().to_owned(),
                path,
            })
        }
        (PresetSpec::File { path }, PresetChange::Delete) => {
            studio_project::delete_user_preset(path)?;
            Ok(Response::Done)
        }
        (PresetSpec::Factory { id }, PresetChange::Rename { .. } | PresetChange::Delete) => {
            Err(studio_project::ProjectError::NotUserPreset(id.into()).into())
        }
        (PresetSpec::Factory { id }, PresetChange::Favourite { favourite }) => {
            find_factory_preset(id).ok_or_else(|| Invalid::UnknownPreset(id.clone()))?;
            studio_project::set_favourite(&studio_project::factory_preset_key(id), *favourite)?;
            Ok(Response::Done)
        }
        (PresetSpec::File { path }, PresetChange::Favourite { favourite }) => {
            let key = studio_project::preset_key(path)
                .ok_or_else(|| Invalid::PresetPath(path.clone()))?;
            studio_project::set_favourite(&key, *favourite)?;
            Ok(Response::Done)
        }
    }
}
