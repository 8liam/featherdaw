//! Writing `.osp` files.

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{ErrorKind, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::Serialize;
use studio_core::Project;
use studio_library::packs;

use crate::config::{TEMP_ATTEMPTS, TEMP_SUFFIX};
use crate::error::ProjectError;

/// Writes a project atomically.
pub fn save_project(project: &Project, path: &Path) -> Result<(), ProjectError> {
    let mut snapshot = project.clone();
    let directory = project_directory(path)?;
    let packs_root = packs::root();
    let mut folders = FolderCache::new();
    for sample in &mut snapshot.samples {
        if packs::relative_reference(&sample.path).is_some() {
            sample.relative_path = None;
            continue;
        }
        sample.path = std::path::absolute(&sample.path).map_err(|source| ProjectError::Io {
            path: sample.path.clone(),
            source,
        })?;
        if let Some(reference) = packs_root
            .as_deref()
            .and_then(|root| packs::reference_for(root, &sample.path))
        {
            sample.path = reference;
            sample.relative_path = None;
            continue;
        }
        #[cfg(windows)]
        let absolute = dunce::simplified(&sample.path);
        #[cfg(not(windows))]
        let absolute = &sample.path;
        sample.relative_path = shortest_relative(absolute, &directory, &mut folders);
    }
    write_json(path, &snapshot)
}

/// Counts temporary files, so writers in one process never share a name.
static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

/// Creates `<path>.<pid>.<n>.tmp`. Exclusive creation keeps a stale file
/// from a crashed process with the same pid from being reused; the next
/// number is tried instead.
pub(crate) fn create_temp(path: &Path) -> std::io::Result<(PathBuf, File)> {
    let mut last = None;
    for _ in 0..TEMP_ATTEMPTS {
        let mut name = path.as_os_str().to_owned();
        let count = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        name.push(format!(".{}.{count}{TEMP_SUFFIX}", std::process::id()));
        let temp = PathBuf::from(name);
        match File::create_new(&temp) {
            Ok(file) => return Ok((temp, file)),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => last = Some(error),
            Err(error) => return Err(error),
        }
    }
    Err(last.unwrap_or_else(|| ErrorKind::AlreadyExists.into()))
}

pub(crate) fn write_json(path: &Path, value: &impl Serialize) -> Result<(), ProjectError> {
    let io_error = |source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    };
    let bytes = serde_json::to_vec_pretty(value).map_err(|source| ProjectError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    // Each writer gets its own temporary file, and the rename replaces the
    // target atomically, so concurrent saves never see half a file.
    let (temp, mut file) = create_temp(path).map_err(io_error)?;
    let written = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    let result = written
        .and_then(|()| fs::rename(&temp, path))
        .map_err(io_error);
    if result.is_err()
        && let Err(error) = fs::remove_file(&temp)
    {
        tracing::warn!(%error, path = %temp.display(), "could not remove temporary file");
    }
    result
}

pub(crate) fn project_directory(path: &Path) -> Result<PathBuf, ProjectError> {
    let folder = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    canonical_folder(folder).map_err(|source| ProjectError::Io {
        path: folder.to_path_buf(),
        source,
    })
}

fn canonical_folder(folder: &Path) -> std::io::Result<PathBuf> {
    #[cfg(windows)]
    return dunce::canonicalize(folder);
    #[cfg(not(windows))]
    folder.canonicalize()
}

/// Canonical forms of the sample folders seen in one save, so the file
/// system is asked once per folder rather than once per sample.
type FolderCache = HashMap<PathBuf, Option<PathBuf>>;

/// The project directory is canonical, but the sample path may not be. Tries
/// the path as given and with its folder canonicalized, and keeps the one that
/// climbs least: a symlink such as macOS /var otherwise climbs to the root, while
/// a symlinked samples folder inside the project should stay `samples/...`.
fn shortest_relative(path: &Path, directory: &Path, folders: &mut FolderCache) -> Option<PathBuf> {
    let canonical = path
        .parent()
        .and_then(|folder| {
            folders
                .entry(folder.to_path_buf())
                .or_insert_with(|| canonical_folder(folder).ok())
                .clone()
        })
        .zip(path.file_name())
        .map(|(folder, name)| folder.join(name));
    let climbs = |relative: &PathBuf| {
        relative
            .components()
            .filter(|component| matches!(component, Component::ParentDir))
            .count()
    };
    [
        relative_to(path, directory),
        canonical.and_then(|canonical| relative_to(&canonical, directory)),
    ]
    .into_iter()
    .flatten()
    .min_by_key(climbs)
}

pub(crate) fn relative_to(path: &Path, directory: &Path) -> Option<PathBuf> {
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
    #[cfg(windows)]
    let relative = portable_relative_path(&relative);
    Some(relative)
}

// Save relative paths with separators both Windows and Unix can read.
#[cfg(windows)]
fn portable_relative_path(path: &Path) -> PathBuf {
    let mut portable = std::ffi::OsString::new();
    for part in path.components() {
        if !portable.is_empty() {
            portable.push("/");
        }
        portable.push(part.as_os_str());
    }
    portable.into()
}

#[cfg(test)]
mod write_tests {
    use std::sync::{Arc, Barrier};

    use super::*;

    const WRITERS: usize = 8;
    const WRITES: usize = 50;

    #[test]
    fn concurrent_writers_all_succeed_and_leave_no_temp_files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.json");
        let barrier = Arc::new(Barrier::new(WRITERS));
        let writers: Vec<_> = (0..WRITERS)
            .map(|writer| {
                let path = path.clone();
                let barrier = barrier.clone();
                std::thread::spawn(move || {
                    barrier.wait();
                    for write in 0..WRITES {
                        write_json(&path, &(writer * WRITES + write)).unwrap();
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }
        let value: usize = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert!(value < WRITERS * WRITES);
        let names: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["settings.json"]);
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn keeps_a_symlinked_samples_folder_inside_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let project = root.join("proj");
        let elsewhere = root.join("drive/library");
        fs::create_dir_all(&project).unwrap();
        fs::create_dir_all(&elsewhere).unwrap();
        std::os::unix::fs::symlink(&elsewhere, project.join("samples")).unwrap();
        let sample = project.join("samples/kick.wav");
        assert_eq!(
            shortest_relative(&sample, &project, &mut FolderCache::new()),
            Some(PathBuf::from("samples/kick.wav"))
        );
    }

    #[test]
    fn sees_through_a_symlinked_parent_of_the_project() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        let real = root.join("real");
        fs::create_dir_all(real.join("proj")).unwrap();
        fs::create_dir_all(real.join("samples")).unwrap();
        std::os::unix::fs::symlink(&real, root.join("link")).unwrap();
        let directory = real.join("proj");
        let sample = root.join("link/samples/kick.wav");
        assert_eq!(
            shortest_relative(&sample, &directory, &mut FolderCache::new()),
            Some(PathBuf::from("../samples/kick.wav"))
        );
    }
}
