//! Unpacking a zipped project into a folder.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Component, Path, PathBuf};

use zip::ZipArchive;

use crate::config::{PACKAGE_MAX_BYTES, PROJECT_EXTENSION};
use crate::error::ProjectError;

/// Why a package is refused.
const ENTRY_ESCAPES: &str = "an entry points outside the package folder";
const ENTRY_LINK: &str = "an entry is a symbolic link";
const NO_PROJECT: &str = "the package holds no .osp file at its top level";
const MANY_PROJECTS: &str = "the package holds more than one .osp file at its top level";
const TOO_LARGE: &str = "the package unpacks to more than 16 GiB";
const NOT_EMPTY: &str = "the folder to unpack into is not empty";
const NOT_FOLDER: &str = "the path to unpack into is not a folder";

/// One entry to write.
struct Planned {
    index: usize,
    path: PathBuf,
    folder: bool,
}

/// Unpacks the zip at `path` into `folder` and returns the project file in
/// it. `folder` must be missing or empty. Every entry is checked before
/// anything is written: entries that would land outside `folder`, symbolic
/// links, and packages without exactly one top-level `.osp` file are
/// refused. On failure nothing is left behind in `folder`.
pub fn unpack_package(path: &Path, folder: &Path) -> Result<PathBuf, ProjectError> {
    let package_error = |reason| ProjectError::Package {
        path: path.to_path_buf(),
        reason,
    };
    let zip_error = |source| ProjectError::Zip {
        path: path.to_path_buf(),
        source,
    };
    let file = File::open(path).map_err(|source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    let mut archive = ZipArchive::new(file).map_err(zip_error)?;
    let (planned, project) = plan(&mut archive).map_err(|error| match error {
        PlanError::Zip(source) => zip_error(source),
        PlanError::Refused(reason) => package_error(reason),
    })?;
    let created = prepare_folder(folder)?;
    let written = write_entries(&mut archive, &planned, folder);
    if let Err(error) = written {
        clean_up(folder, created);
        return Err(match error {
            WriteError::Zip(source) => zip_error(source),
            WriteError::Io(path, source) => ProjectError::Io { path, source },
            WriteError::TooLarge => package_error(TOO_LARGE),
        });
    }
    Ok(folder.join(project))
}

enum PlanError {
    Zip(zip::result::ZipError),
    Refused(&'static str),
}

/// Checks every entry and finds the project file.
fn plan(archive: &mut ZipArchive<File>) -> Result<(Vec<Planned>, PathBuf), PlanError> {
    let mut planned = Vec::with_capacity(archive.len());
    let mut projects = Vec::new();
    let mut total: u64 = 0;
    for index in 0..archive.len() {
        let entry = archive.by_index(index).map_err(PlanError::Zip)?;
        if entry.is_symlink() {
            return Err(PlanError::Refused(ENTRY_LINK));
        }
        // `enclosed_name` would quietly drop a leading root; refuse it instead.
        let raw = entry.name().map_err(PlanError::Zip)?;
        let rooted = raw.starts_with(['/', '\\']) || raw.as_bytes().get(1) == Some(&b':');
        if rooted {
            return Err(PlanError::Refused(ENTRY_ESCAPES));
        }
        let path = entry
            .enclosed_name()
            .filter(|path| {
                path.components()
                    .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
            })
            .ok_or(PlanError::Refused(ENTRY_ESCAPES))?;
        let folder = entry.is_dir();
        total = total.saturating_add(entry.size());
        if total > PACKAGE_MAX_BYTES {
            return Err(PlanError::Refused(TOO_LARGE));
        }
        let top_level = path.components().count() == 1;
        let is_project = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case(PROJECT_EXTENSION));
        if !folder && top_level && is_project {
            projects.push(path.clone());
        }
        planned.push(Planned {
            index,
            path,
            folder,
        });
    }
    match projects.len() {
        0 => Err(PlanError::Refused(NO_PROJECT)),
        1 => Ok((planned, projects.swap_remove(0))),
        _ => Err(PlanError::Refused(MANY_PROJECTS)),
    }
}

/// Makes sure `folder` exists and is empty. Returns whether it was created.
fn prepare_folder(folder: &Path) -> Result<bool, ProjectError> {
    let io_error = |source| ProjectError::Io {
        path: folder.to_path_buf(),
        source,
    };
    let refuse = |reason| ProjectError::Package {
        path: folder.to_path_buf(),
        reason,
    };
    match fs::read_dir(folder) {
        Ok(mut entries) => {
            if entries.next().is_some() {
                return Err(refuse(NOT_EMPTY));
            }
            Ok(false)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            fs::create_dir_all(folder).map_err(io_error)?;
            Ok(true)
        }
        Err(_) if folder.exists() => Err(refuse(NOT_FOLDER)),
        Err(error) => Err(io_error(error)),
    }
}

enum WriteError {
    Zip(zip::result::ZipError),
    Io(PathBuf, io::Error),
    TooLarge,
}

fn write_entries(
    archive: &mut ZipArchive<File>,
    planned: &[Planned],
    folder: &Path,
) -> Result<(), WriteError> {
    // Declared sizes can lie, so the budget also caps the bytes copied.
    let mut budget = PACKAGE_MAX_BYTES;
    for entry in planned {
        let target = folder.join(&entry.path);
        let io_error = |source| WriteError::Io(target.clone(), source);
        if entry.folder {
            fs::create_dir_all(&target).map_err(io_error)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(io_error)?;
        }
        let mut output = File::create_new(&target).map_err(io_error)?;
        let input = archive.by_index(entry.index).map_err(WriteError::Zip)?;
        let copied = io::copy(&mut input.take(budget.saturating_add(1)), &mut output)
            .map_err(io_error)?;
        if copied > budget {
            return Err(WriteError::TooLarge);
        }
        budget -= copied;
    }
    Ok(())
}

/// Removes what a failed unpack wrote, leaving an empty folder the caller
/// had made itself.
fn clean_up(folder: &Path, created: bool) {
    let result = fs::remove_dir_all(folder).and_then(|()| {
        if created {
            Ok(())
        } else {
            fs::create_dir(folder)
        }
    });
    if let Err(error) = result {
        tracing::warn!(%error, path = %folder.display(), "could not clean up a failed unpack");
    }
}
