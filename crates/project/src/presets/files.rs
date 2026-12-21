//! Preset file IO.

use std::fs;
use std::path::{Path, PathBuf};

use std::collections::BTreeSet;

use studio_library::presets;
use studio_plugin::{Preset, ProcessorId, factory_tags};

use super::config::FACTORY_KEY_PREFIX;
use super::types::{PresetEntry, PresetSource};
use super::user::{load_favourites, preset_key};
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
    let favourites = load_favourites();
    let mut factory = presets::root()
        .map(|root| {
            scan(
                &root,
                Some(processor),
                PresetSource::Factory,
                true,
                &favourites,
            )
        })
        .unwrap_or_default();
    let mut user = presets::user_dir(processor.as_str())
        .map(|dir| {
            scan(
                &dir,
                Some(processor),
                PresetSource::User,
                false,
                &favourites,
            )
        })
        .unwrap_or_default();
    for list in [&mut factory, &mut user] {
        list.sort_by_key(|entry| entry.name.to_lowercase());
    }
    factory.extend(user);
    factory
}

/// Every user preset of every processor, sorted by processor, then name.
pub fn list_user_presets() -> Vec<PresetEntry> {
    let favourites = load_favourites();
    let Some(root) = presets::user_root() else {
        return Vec::new();
    };
    let Ok(folders) = fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut found = Vec::new();
    for folder in folders.filter_map(Result::ok).map(|entry| entry.path()) {
        if folder.is_dir() {
            found.extend(scan(&folder, None, PresetSource::User, false, &favourites));
        }
    }
    found.sort_by(|a, b| {
        (a.processor.as_str(), a.name.to_lowercase())
            .cmp(&(b.processor.as_str(), b.name.to_lowercase()))
    });
    found
}

fn scan(
    folder: &Path,
    processor: Option<&ProcessorId>,
    source: PresetSource,
    deep: bool,
    favourites: &BTreeSet<String>,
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
                    Ok(preset)
                        if processor.is_none_or(|wanted| *wanted == preset.config.processor) =>
                    {
                        let key = preset_key(&path);
                        let tags = match (&key, preset.tags.is_empty()) {
                            (Some(key), true) => key
                                .strip_prefix(FACTORY_KEY_PREFIX)
                                .map(factory_tags)
                                .unwrap_or_default(),
                            _ => preset.tags,
                        };
                        found.push(PresetEntry {
                            name: preset.name,
                            favourite: key.is_some_and(|key| favourites.contains(&key)),
                            path,
                            source,
                            tags,
                            processor: preset.config.processor,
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
