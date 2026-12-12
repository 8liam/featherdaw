//! Finding CLAP files and listing the plugins inside.

use std::path::{Path, PathBuf};

use studio_host_common::{
    PluginDescriptor, PluginFormat, PluginKind, ScanError, category_from_tags, find_bundles,
    home_join,
};

use crate::config::{
    EXTENSION, FEATURE_ANALYZER, FEATURE_EFFECT, FEATURE_INSTRUMENT, NON_CATEGORY_FEATURES,
    PATH_ENV,
};
use crate::ffi;

/// Folders searched for CLAP plugins: `CLAP_PATH`, then the standard ones.
pub fn search_paths() -> Vec<PathBuf> {
    let mut defaults = Vec::new();
    #[cfg(target_os = "macos")]
    {
        defaults.extend(home_join("Library/Audio/Plug-Ins/CLAP"));
        defaults.push(PathBuf::from("/Library/Audio/Plug-Ins/CLAP"));
    }
    #[cfg(target_os = "windows")]
    {
        if let Some(common) = std::env::var_os("COMMONPROGRAMFILES") {
            defaults.push(PathBuf::from(common).join("CLAP"));
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            defaults.push(PathBuf::from(local).join("Programs/Common/CLAP"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        defaults.extend(home_join(".clap"));
        defaults.push(PathBuf::from("/usr/lib/clap"));
    }
    let _ = home_join;
    studio_host_common::search_paths(PATH_ENV, defaults)
}

/// Every `.clap` file or bundle in `roots`.
pub fn find_plugins(roots: &[PathBuf]) -> Vec<PathBuf> {
    find_bundles(roots, EXTENSION)
}

/// Loads `path` and lists its plugins. Runs plugin code: call it from a
/// scanner process.
pub fn scan_file(path: &Path) -> Result<Vec<PluginDescriptor>, ScanError> {
    let entry = ffi::load_entry(path).map_err(|reason| ScanError::new(path, reason))?;
    let factory = entry
        .get_plugin_factory()
        .ok_or_else(|| ScanError::new(path, "no plugin factory"))?;
    let mut found = Vec::new();
    for descriptor in factory.plugin_descriptors() {
        let Some(id) = descriptor.id().and_then(|id| id.to_str().ok()) else {
            continue;
        };
        let text = |value: Option<&std::ffi::CStr>| {
            value
                .and_then(|value| value.to_str().ok())
                .unwrap_or_default()
                .to_owned()
        };
        let features: Vec<String> = descriptor
            .features()
            .filter_map(|feature| feature.to_str().ok().map(str::to_owned))
            .collect();
        let has = |name: &str| features.iter().any(|feature| feature == name);
        let kind = if has(FEATURE_INSTRUMENT) {
            PluginKind::Instrument
        } else if has(FEATURE_EFFECT) || has(FEATURE_ANALYZER) {
            PluginKind::Effect
        } else {
            continue;
        };
        let name = text(descriptor.name());
        found.push(PluginDescriptor {
            format: PluginFormat::Clap,
            format_id: id.to_owned(),
            name: if name.is_empty() { id.to_owned() } else { name },
            vendor: text(descriptor.vendor()),
            version: text(descriptor.version()),
            kind,
            category: category_from_tags(
                features.iter().map(String::as_str),
                &NON_CATEGORY_FEATURES,
            ),
            path: path.to_path_buf(),
        });
    }
    Ok(found)
}
