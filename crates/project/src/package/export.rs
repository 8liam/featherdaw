//! Writing a project and the files it uses into one zip.

use std::collections::{HashMap, HashSet};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Component, Path, PathBuf};

use studio_core::Project;
use studio_library::packs;
use studio_plugin::builtin::sfz_sample_files;
use zip::write::{SimpleFileOptions, ZipWriter};
use zip::{CompressionMethod, result::ZipError};

use super::types::PackageReport;
use crate::config::{PACKAGE_AUDIO_DIR, PACKAGE_IMPULSE_DIR, PACKAGE_PATCH_DIR, PROJECT_EXTENSION};
use crate::error::ProjectError;
use crate::io::refs::{FileKind, map_file_refs};
use crate::io::save::create_temp;

/// Writes `project` and every sample, impulse and patch file it points at
/// into the zip at `path`, as FL's "Export zipped loop package". Paths in
/// the packaged project are relative to its folder, so the unpacked folder
/// opens anywhere. A file that is not found keeps its old path and is
/// listed in the report. `pack:/` references stay as they are.
pub fn export_package(project: &Project, path: &Path) -> Result<PackageReport, ProjectError> {
    let mut snapshot = project.clone();
    let mut bundle = Bundle::default();
    map_file_refs(&mut snapshot, |file, kind| bundle.add(file, kind));
    for sample in &mut snapshot.samples {
        if sample.path.is_relative() && packs::relative_reference(&sample.path).is_none() {
            sample.relative_path = Some(sample.path.clone());
        }
    }
    let stem = path
        .file_stem()
        .map_or_else(|| snapshot.meta.name.clone(), |stem| entry_part(stem));
    let project_entry = format!("{stem}.{PROJECT_EXTENSION}");
    let json = serde_json::to_vec_pretty(&snapshot).map_err(|source| ProjectError::Json {
        path: path.to_path_buf(),
        source,
    })?;
    write_zip(path, &project_entry, &json, &bundle.entries)?;
    Ok(PackageReport {
        path: path.to_path_buf(),
        files: bundle.entries.len(),
        missing: bundle.missing,
    })
}

/// The files going into the zip.
#[derive(Default)]
struct Bundle {
    /// Entry name and source file, in the order added.
    entries: Vec<(String, PathBuf)>,
    /// Canonical source file to the entry the project points at.
    by_source: HashMap<PathBuf, String>,
    /// Entry names in lower case, so case-insensitive file systems unpack
    /// every file.
    taken: HashSet<String>,
    /// Files that were not found.
    missing: Vec<PathBuf>,
}

impl Bundle {
    /// Adds `path` once and returns the entry name to point at instead.
    fn add(&mut self, path: &Path, kind: FileKind) -> Option<PathBuf> {
        let absolute = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let Some(canonical) = absolute.canonicalize().ok().filter(|file| file.is_file()) else {
            if !self.missing.contains(&absolute) {
                self.missing.push(absolute);
            }
            return None;
        };
        if let Some(entry) = self.by_source.get(&canonical) {
            return Some(PathBuf::from(entry));
        }
        let entry = match kind {
            FileKind::Audio => self.push(PACKAGE_AUDIO_DIR, &canonical),
            FileKind::Impulse => self.push(PACKAGE_IMPULSE_DIR, &canonical),
            FileKind::Patch => self.push_patch(&canonical),
        };
        self.by_source.insert(canonical, entry.clone());
        Some(PathBuf::from(entry))
    }

    /// Adds `file` to `folder` under a name no other entry has.
    fn push(&mut self, folder: &str, file: &Path) -> String {
        let name = file.file_name().map(entry_part).unwrap_or_default();
        let entry = self.unique(folder, &name);
        self.entries.push((entry.clone(), file.to_path_buf()));
        entry
    }

    /// Adds an SF2 file like any other, or an SFZ file into a folder of its
    /// own together with the samples it plays, keeping their layout so its
    /// relative sample paths still work.
    fn push_patch(&mut self, file: &Path) -> String {
        let samples = match sfz_sample_files(file) {
            Ok(samples) if !samples.is_empty() => samples,
            _ => return self.push(PACKAGE_PATCH_DIR, file),
        };
        let mut found = Vec::new();
        for sample in samples {
            match sample.canonicalize().ok().filter(|path| path.is_file()) {
                Some(path) => found.push(path),
                None if !self.missing.contains(&sample) => self.missing.push(sample),
                None => {}
            }
        }
        let Some(base) = common_folder(file, &found) else {
            return self.push(PACKAGE_PATCH_DIR, file);
        };
        let stem = file.file_stem().map(entry_part).unwrap_or_default();
        let folder = self.unique(PACKAGE_PATCH_DIR, &stem);
        let mut patch_entry = String::new();
        for source in std::iter::once(file.to_path_buf()).chain(found) {
            let Some(inner) = source.strip_prefix(&base).ok().and_then(entry_path) else {
                continue;
            };
            let entry = format!("{folder}/{inner}");
            if self.taken.insert(entry.to_lowercase()) {
                if source == file {
                    patch_entry.clone_from(&entry);
                }
                self.entries.push((entry, source));
            }
        }
        patch_entry
    }

    /// `folder/name`, or `folder/name (2).ext` and up when that is taken.
    fn unique(&mut self, folder: &str, name: &str) -> String {
        let path = Path::new(name);
        let stem = path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let extension = path
            .extension()
            .map(|ext| format!(".{}", ext.to_string_lossy()))
            .unwrap_or_default();
        let mut entry = format!("{folder}/{name}");
        let mut number = 1;
        while !self.taken.insert(entry.to_lowercase()) {
            number += 1;
            entry = format!("{folder}/{stem} ({number}){extension}");
        }
        entry
    }
}

/// One path part as an entry name part. Backslashes would read as
/// separators on Windows.
fn entry_part(part: &std::ffi::OsStr) -> String {
    part.to_string_lossy().replace('\\', "_")
}

/// A relative path as an entry name, or `None` if it climbs or is empty.
fn entry_path(path: &Path) -> Option<String> {
    let mut parts = Vec::new();
    for component in path.components() {
        match component {
            Component::Normal(part) => parts.push(entry_part(part)),
            Component::CurDir => {}
            _ => return None,
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// The deepest folder holding `file` and every one of `others`.
fn common_folder(file: &Path, others: &[PathBuf]) -> Option<PathBuf> {
    let mut base = file.parent()?.to_path_buf();
    for other in others {
        while !other.starts_with(&base) {
            base = base.parent()?.to_path_buf();
        }
    }
    Some(base)
}

/// Writes the zip to a temporary file and renames it over `path`.
fn write_zip(
    path: &Path,
    project_entry: &str,
    project: &[u8],
    files: &[(String, PathBuf)],
) -> Result<(), ProjectError> {
    let io_error = |path: &Path| {
        let path = path.to_path_buf();
        move |source| ProjectError::Io { path, source }
    };
    let (temp, file) = create_temp(path).map_err(io_error(path))?;
    let written = fill_zip(file, project_entry, project, files)
        .and_then(|file| file.sync_all().map_err(ZipError::Io))
        .map_err(|source| match source {
            ZipError::Io(source) => ProjectError::Io {
                path: path.to_path_buf(),
                source,
            },
            source => ProjectError::Zip {
                path: path.to_path_buf(),
                source,
            },
        })
        .and_then(|()| fs::rename(&temp, path).map_err(io_error(path)));
    if written.is_err()
        && let Err(error) = fs::remove_file(&temp)
    {
        tracing::warn!(%error, path = %temp.display(), "could not remove temporary file");
    }
    written
}

fn fill_zip(
    file: File,
    project_entry: &str,
    project: &[u8],
    files: &[(String, PathBuf)],
) -> Result<File, ZipError> {
    let mut zip = ZipWriter::new(file);
    let compressed = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    zip.start_file(project_entry, compressed)?;
    zip.write_all(project)?;
    // Audio barely compresses, so media is stored as is.
    let stored = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (entry, source) in files {
        let mut input = File::open(source)?;
        let large = input.metadata()?.len() >= u64::from(u32::MAX);
        zip.start_file(entry.as_str(), stored.large_file(large))?;
        io::copy(&mut input, &mut zip)?;
    }
    zip.finish()
}
