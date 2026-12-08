//! Finding samples that moved.

use std::collections::HashSet;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use studio_core::{Project, SampleId};

/// Repoints missing samples and returns those still missing.
///
/// The loader tries paths relative to the project file. For a project built
/// in memory, relative paths are interpreted from the working directory.
pub fn resolve_missing_samples(project: &mut Project, search_roots: &[PathBuf]) -> Vec<SampleId> {
    resolve(project, Path::new("."), search_roots)
}

pub(super) fn resolve(
    project: &mut Project,
    directory: &Path,
    search_roots: &[PathBuf],
) -> Vec<SampleId> {
    for sample in &mut project.samples {
        if !sample.path.is_file()
            && let Some(relative) = &sample.relative_path
        {
            let candidate = directory.join(relative);
            if candidate.is_file()
                && let Ok(path) = std::path::absolute(candidate)
            {
                sample.path = path;
            }
        }
    }

    for root in search_roots {
        let mut names: HashSet<_> = project
            .samples
            .iter()
            .filter(|sample| !sample.path.is_file())
            .filter_map(|sample| sample_name(sample).map(OsString::from))
            .collect();
        if names.is_empty() {
            break;
        }
        let mut dirs = vec![root.clone()];
        while let Some(dir) = dirs.pop() {
            if names.is_empty() {
                break;
            }
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue;
            };
            // Deterministic when the same filename occurs twice under one root.
            let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
            entries.sort_unstable_by_key(std::fs::DirEntry::file_name);
            let mut subdirs = Vec::new();
            for entry in entries {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                if kind.is_dir() {
                    subdirs.push(entry.path());
                } else if names.contains(&entry.file_name())
                    && entry.path().is_file()
                    && let Ok(path) = std::path::absolute(entry.path())
                {
                    let name = entry.file_name();
                    names.remove(&name);
                    for sample in &mut project.samples {
                        if sample_name(sample) == Some(name.as_os_str()) && !sample.path.is_file() {
                            sample.path = path.clone();
                        }
                    }
                }
            }
            dirs.extend(subdirs.into_iter().rev());
        }
    }
    project
        .samples
        .iter()
        .filter(|sample| !sample.path.is_file())
        .map(|sample| sample.id)
        .collect()
}

fn sample_name(sample: &studio_core::SampleRef) -> Option<&std::ffi::OsStr> {
    sample
        .relative_path
        .as_deref()
        .and_then(Path::file_name)
        .or_else(|| sample.path.file_name())
}
