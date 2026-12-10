//! `library.json` in the config directory.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use studio_utils::paths::config_dir;

use crate::config::{CONFIG_FILE, CONFIG_VERSION, MAX_LIBRARY_FOLDERS};
use crate::error::LibraryError;
use crate::types::{LibraryConfig, LibraryFolder, LibraryFolderId};

#[derive(Deserialize)]
struct ConfigFile {
    version: u32,
    folders: Vec<LibraryFolder>,
}

#[derive(Serialize)]
struct ConfigFileRef<'a> {
    version: u32,
    folders: &'a [LibraryFolder],
}

/// Reads the folder list. A missing file means an empty list.
pub fn load_config() -> Result<LibraryConfig, LibraryError> {
    load_from(&config_dir()?.join(CONFIG_FILE))
}

/// Writes the folder list using an atomic replacement.
pub fn save_config(config: &LibraryConfig) -> Result<(), LibraryError> {
    save_to(&config_dir()?.join(CONFIG_FILE), config)
}

impl LibraryConfig {
    /// Registers an existing directory unless one of the roots already contains it.
    pub fn add_folder(&mut self, path: &Path) -> Result<LibraryFolderId, LibraryError> {
        let path = path
            .canonicalize()
            .map_err(|error| LibraryError::io(path, error))?;
        if !path.is_dir() {
            return Err(LibraryError::NotDirectory(path));
        }
        if self
            .folders
            .iter()
            .any(|folder| path.starts_with(&folder.path))
        {
            return Err(LibraryError::AlreadyInLibrary(path));
        }
        if self.folders.len() >= MAX_LIBRARY_FOLDERS {
            return Err(LibraryError::FolderLimit);
        }

        let id = (0..=MAX_LIBRARY_FOLDERS as u32)
            .map(LibraryFolderId)
            .find(|id| self.folders.iter().all(|folder| folder.id != *id))
            .ok_or(LibraryError::FolderLimit)?;
        let display_name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into();
        self.folders.push(LibraryFolder {
            id,
            path,
            display_name,
        });
        Ok(id)
    }
}

fn validate(folders: &[LibraryFolder]) -> Result<(), LibraryError> {
    if folders.len() > MAX_LIBRARY_FOLDERS {
        return Err(LibraryError::FolderLimit);
    }
    let mut ids = HashSet::new();
    for folder in folders {
        if !ids.insert(folder.id) {
            return Err(LibraryError::DuplicateFolderId(folder.id.0));
        }
    }
    Ok(())
}

fn load_from(path: &Path) -> Result<LibraryConfig, LibraryError> {
    let data = match fs::read(path) {
        Ok(data) => data,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(LibraryConfig::default());
        }
        Err(error) => return Err(LibraryError::io(path, error)),
    };
    let file: ConfigFile = serde_json::from_slice(&data)?;
    if file.version != CONFIG_VERSION {
        return Err(LibraryError::Version(file.version));
    }
    validate(&file.folders)?;
    Ok(LibraryConfig {
        folders: file.folders,
    })
}

fn save_to(path: &Path, config: &LibraryConfig) -> Result<(), LibraryError> {
    validate(&config.folders)?;
    let data = serde_json::to_vec_pretty(&ConfigFileRef {
        version: CONFIG_VERSION,
        folders: &config.folders,
    })?;
    write_atomic(path, &data)
}

/// Writes `data` to a temporary file next to `path`, then renames it over `path`.
pub(crate) fn write_atomic(path: &Path, data: &[u8]) -> Result<(), LibraryError> {
    static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);

    let (temporary, mut file) = loop {
        let number = NEXT_TEMP.fetch_add(1, Ordering::Relaxed);
        let temporary = path.with_extension(format!("{}.{}.tmp", std::process::id(), number));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(LibraryError::io(&temporary, error)),
        }
    };
    let written = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    let result = written
        .map_err(|error| LibraryError::io(&temporary, error))
        .and_then(|()| fs::rename(&temporary, path).map_err(|error| LibraryError::io(path, error)));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_round_trip_and_atomic_replacement() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(CONFIG_FILE);
        assert_eq!(load_from(&path).unwrap(), LibraryConfig::default());
        let mut config = LibraryConfig::default();
        config.add_folder(dir.path()).unwrap();
        save_to(&path, &config).unwrap();
        assert_eq!(load_from(&path).unwrap(), config);
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(json["version"], 1);
        assert_eq!(json["folders"][0]["id"], 0);

        // A reader with the original file open keeps reading it after replacement.
        use std::io::Read as _;
        let mut old_file = fs::File::open(&path).unwrap();
        save_to(&path, &LibraryConfig::default()).unwrap();
        let mut old = Vec::new();
        old_file.read_to_end(&mut old).unwrap();
        assert_eq!(
            serde_json::from_slice::<ConfigFile>(&old).unwrap().folders,
            config.folders
        );
        assert!(load_from(&path).unwrap().folders.is_empty());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn duplicate_and_nested_folders_are_rejected() {
        let dir = tempfile::tempdir().unwrap();
        let child = dir.path().join("child");
        fs::create_dir(&child).unwrap();
        let mut config = LibraryConfig::default();
        config.add_folder(dir.path()).unwrap();
        for path in [dir.path(), child.as_path()] {
            assert!(matches!(
                config.add_folder(path),
                Err(LibraryError::AlreadyInLibrary(_))
            ));
        }
        assert!(matches!(
            config.add_folder(&child.join("missing")),
            Err(LibraryError::Io { .. })
        ));
        assert_eq!(config.folders.len(), 1);
    }
}
