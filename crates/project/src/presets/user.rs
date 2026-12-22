//! User presets: saving, renaming and deleting files in the user preset
//! folder, and the favourites list shared by factory and user presets.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use studio_library::presets;
use studio_plugin::{Preset, ProcessorConfig};

use super::config::{
    EMPTY_NAME, FACTORY_KEY_PREFIX, FAVOURITES_FILE, FAVOURITES_VERSION, LONG_NAME,
    PRESET_NAME_MAX, USER_KEY_PREFIX,
};
use super::files::{load_preset, save_preset, user_preset_path};
use crate::error::ProjectError;
use crate::io::save::write_json;

/// Checks that `name` can name a preset: not blank, at most
/// `PRESET_NAME_MAX` characters. The file name is made safe separately.
pub fn check_preset_name(name: &str) -> Result<(), ProjectError> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ProjectError::PresetName(EMPTY_NAME));
    }
    if name.chars().count() > PRESET_NAME_MAX {
        return Err(ProjectError::PresetName(LONG_NAME));
    }
    Ok(())
}

fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> ProjectError + '_ {
    move |source| ProjectError::Io {
        path: path.to_path_buf(),
        source,
    }
}

fn user_root() -> Result<PathBuf, ProjectError> {
    let root = presets::user_root().ok_or(ProjectError::NoPresetFolder)?;
    fs::create_dir_all(&root).map_err(io_error(&root))?;
    fs::canonicalize(&root).map_err(io_error(&root))
}

/// `path` made absolute and checked to be a preset file inside the user
/// preset folder.
fn user_file(path: &Path) -> Result<PathBuf, ProjectError> {
    let refuse = || ProjectError::NotUserPreset(path.to_path_buf());
    if !presets::is_preset(path) {
        return Err(refuse());
    }
    let root = user_root()?;
    let file = fs::canonicalize(path).map_err(|_| refuse())?;
    if file.starts_with(&root) && file.is_file() {
        Ok(file)
    } else {
        Err(refuse())
    }
}

/// Saves `config` as the user preset `name` with `tags`, replacing a user
/// preset of the same name for the same processor. Returns the file.
pub fn save_user_preset(
    config: ProcessorConfig,
    name: &str,
    tags: &[String],
) -> Result<(PathBuf, Preset), ProjectError> {
    check_preset_name(name)?;
    let name = name.trim();
    let path = user_preset_path(&config.processor, name).ok_or(ProjectError::NoPresetFolder)?;
    let preset = Preset::new(name, config).with_tags(tags);
    save_preset(&path, &preset)?;
    Ok((path, preset))
}

/// Renames a user preset: the name inside and the file name. Keeps it a
/// favourite. Refuses a name another user preset of the processor has.
pub fn rename_user_preset(path: &Path, name: &str) -> Result<PathBuf, ProjectError> {
    check_preset_name(name)?;
    let name = name.trim();
    let old = user_file(path)?;
    let mut preset = load_preset(&old)?;
    let new =
        user_preset_path(&preset.config.processor, name).ok_or(ProjectError::NoPresetFolder)?;
    let same_file = fs::canonicalize(&new).is_ok_and(|existing| existing == old);
    if new.exists() && !same_file {
        return Err(ProjectError::PresetExists {
            name: name.to_owned(),
            path: new,
        });
    }
    let old_key = preset_key(&old);
    preset.name = name.to_owned();
    save_preset(&new, &preset)?;
    let new = fs::canonicalize(&new).map_err(io_error(&new))?;
    if new != old {
        fs::remove_file(&old).map_err(io_error(&old))?;
    }
    if let (Some(old_key), Some(new_key)) = (old_key, preset_key(&new))
        && old_key != new_key
    {
        let mut favourites = load_favourites();
        if favourites.remove(&old_key) {
            favourites.insert(new_key);
            save_favourites(&favourites)?;
        }
    }
    Ok(new)
}

/// Deletes a user preset file and drops it from the favourites.
pub fn delete_user_preset(path: &Path) -> Result<(), ProjectError> {
    let file = user_file(path)?;
    let key = preset_key(&file);
    fs::remove_file(&file).map_err(io_error(&file))?;
    if let Some(key) = key {
        let mut favourites = load_favourites();
        if favourites.remove(&key) {
            save_favourites(&favourites)?;
        }
    }
    Ok(())
}

/// The key a favourite is saved under: `factory:` and the factory id for a
/// file in the factory folder, `user:` and the path inside the user folder
/// for a user preset. `None` for files elsewhere.
pub fn preset_key(path: &Path) -> Option<String> {
    let file = fs::canonicalize(path).ok()?;
    let relative = |root: Option<PathBuf>| {
        let root = fs::canonicalize(root?).ok()?;
        let inside = file.strip_prefix(root).ok()?.with_extension("");
        Some(inside.to_string_lossy().replace('\\', "/"))
    };
    relative(presets::root())
        .map(|id| format!("{FACTORY_KEY_PREFIX}{id}"))
        .or_else(|| relative(presets::user_root()).map(|id| format!("{USER_KEY_PREFIX}{id}")))
}

/// The favourites key of a factory preset by its id.
pub fn factory_preset_key(id: &str) -> String {
    format!("{FACTORY_KEY_PREFIX}{id}")
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct FavouritesFile {
    version: u32,
    #[serde(default)]
    presets: BTreeSet<String>,
}

fn favourites_path() -> Option<PathBuf> {
    presets::user_root().map(|root| root.join(FAVOURITES_FILE))
}

/// The favourite preset keys. A missing or broken file has none.
pub fn load_favourites() -> BTreeSet<String> {
    let Some(path) = favourites_path() else {
        return BTreeSet::new();
    };
    let Ok(text) = fs::read_to_string(&path) else {
        return BTreeSet::new();
    };
    match serde_json::from_str::<FavouritesFile>(&text) {
        Ok(file) => file.presets,
        Err(error) => {
            tracing::warn!(%error, "ignored a broken favourites file");
            BTreeSet::new()
        }
    }
}

fn save_favourites(presets: &BTreeSet<String>) -> Result<(), ProjectError> {
    let path = favourites_path().ok_or(ProjectError::NoPresetFolder)?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(io_error(folder))?;
    }
    write_json(
        &path,
        &FavouritesFile {
            version: FAVOURITES_VERSION,
            presets: presets.clone(),
        },
    )
}

/// Marks or unmarks the preset with `key` as a favourite.
pub fn set_favourite(key: &str, favourite: bool) -> Result<(), ProjectError> {
    let mut favourites = load_favourites();
    let changed = if favourite {
        favourites.insert(key.to_owned())
    } else {
        favourites.remove(key)
    };
    if changed {
        save_favourites(&favourites)?;
    }
    Ok(())
}
