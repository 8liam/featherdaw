//! Preset file IO.

use std::fs;
use std::path::{Path, PathBuf};

use studio_library::presets;
use studio_plugin::{Preset, ProcessorId};

use super::types::{PresetEntry, PresetSource};
use crate::error::ProjectError;
use crate::io::save::write_json;

/// Reads and checks a preset file.
pub fn load_preset(path: &Path) -> Result<Preset, ProjectError> {
    let text = fs::read_to_string(path).map_err(|source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    })?;
    Preset::from_json(&text).map_err(|source| ProjectError::Preset {
        path: path.to_path_buf(),
        source,
    })
}

/// Writes a preset atomically, creating its folder.
pub fn save_preset(path: &Path, preset: &Preset) -> Result<(), ProjectError> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|source| ProjectError::Io {
            path: folder.to_path_buf(),
            source,
        })?;
    }
    write_json(path, preset)
}

/// Where a user preset called `name` for `processor` goes.
pub fn user_preset_path(processor: &ProcessorId, name: &str) -> Option<PathBuf> {
    let file = format!("{}.{}", presets::folder_name(name), presets::EXTENSION);
    presets::user_dir(processor.as_str()).map(|dir| dir.join(file))
}

/// Every preset for `processor`: the factory ones, then the user's, each sorted
/// by name. Files that cannot be read are skipped.
pub fn list_presets(processor: &ProcessorId) -> Vec<PresetEntry> {
    let mut factory = presets::root()
        .map(|root| scan(&root, processor, PresetSource::Factory, true))
        .unwrap_or_default();
    let mut user = presets::user_dir(processor.as_str())
        .map(|dir| scan(&dir, processor, PresetSource::User, false))
        .unwrap_or_default();
    for list in [&mut factory, &mut user] {
        list.sort_by_key(|entry| entry.name.to_lowercase());
    }
    factory.extend(user);
    factory
}

fn scan(
    folder: &Path,
    processor: &ProcessorId,
    source: PresetSource,
    deep: bool,
) -> Vec<PresetEntry> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(folder) = pending.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if deep {
                    pending.push(path);
                }
            } else if presets::is_preset(&path) {
                match load_preset(&path) {
                    Ok(preset) if &preset.config.processor == processor => {
                        found.push(PresetEntry {
                            name: preset.name,
                            path,
                            source,
                        });
                    }
                    Ok(_) => {}
                    Err(error) => tracing::warn!(%error, "skipped a preset file"),
                }
            }
        }
    }
    found
}
