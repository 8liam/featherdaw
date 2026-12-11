//! Finding VST3 bundles and listing their classes.

use std::path::{Path, PathBuf};

use studio_host_common::{
    PluginDescriptor, PluginFormat, PluginKind, ScanError, category_from_tags, find_bundles,
};

use crate::config::{
    AUDIO_CLASS, EXTENSION, INSTRUMENT_CATEGORY, NON_CATEGORY_TAGS, PATH_ENV,
    SUB_CATEGORY_SEPARATOR,
};
use crate::ffi::Module;

/// Folders searched for VST3 plugins: `VST3_PATH`, then the standard ones.
pub fn search_paths() -> Vec<PathBuf> {
    let mut defaults = Vec::new();
    #[cfg(target_os = "macos")]
    {
        defaults.extend(studio_host_common::home_join("Library/Audio/Plug-Ins/VST3"));
        defaults.push(PathBuf::from("/Library/Audio/Plug-Ins/VST3"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(common) = std::env::var_os("COMMONPROGRAMFILES") {
            defaults.push(PathBuf::from(common).join("VST3"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            defaults.push(PathBuf::from(local).join("Programs/Common/VST3"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        defaults.extend(studio_host_common::home_join(".vst3"));
        defaults.push(PathBuf::from("/usr/lib/vst3"));
        defaults.push(PathBuf::from("/usr/local/lib/vst3"));
    }
    studio_host_common::search_paths(PATH_ENV, defaults)
}

/// Every `.vst3` bundle or file in `roots`.
pub fn find_plugins(roots: &[PathBuf]) -> Vec<PathBuf> {
    find_bundles(roots, EXTENSION)
}

/// Loads `path` and lists its audio classes. Runs plugin code: call it from
/// a scanner process.
pub fn scan_file(path: &Path) -> Result<Vec<PluginDescriptor>, ScanError> {
    let module = Module::load(path).map_err(|reason| ScanError::new(path, reason))?;
    Ok(module
        .classes()
        .into_iter()
        .filter(|class| class.category == AUDIO_CLASS)
        .map(|class| PluginDescriptor {
            format: PluginFormat::Vst3,
            format_id: class.cid_hex(),
            kind: if class
                .sub_categories
                .split(SUB_CATEGORY_SEPARATOR)
                .any(|part| part == INSTRUMENT_CATEGORY)
            {
                PluginKind::Instrument
            } else {
                PluginKind::Effect
            },
            category: category_from_tags(
                class.sub_categories.split(SUB_CATEGORY_SEPARATOR),
                &NON_CATEGORY_TAGS,
            ),
            name: class.name,
            vendor: class.vendor,
            version: class.version,
            path: path.to_path_buf(),
        })
        .collect())
}
