//! Where preset files live: the bundled factory folder and the user's folder.

use std::path::{Path, PathBuf};

use studio_utils::paths::config_dir;

use crate::packs::bundled_root;

/// Extension of a preset file, without the dot.
pub const EXTENSION: &str = "ospreset";
const FACTORY_DIR: &str = "presets";
const USER_DIR: &str = "presets";

/// The factory presets shipped with the executable, or the source tree's copy.
pub fn root() -> Option<PathBuf> {
    bundled_root(FACTORY_DIR)
}

/// The folder that holds every user preset, inside the config directory.
pub fn user_root() -> Option<PathBuf> {
    config_dir().ok().map(|dir| dir.join(USER_DIR))
}

/// The user's folder for one processor. Ids such as `au:aufx:dely:appl` are
/// turned into a name every file system accepts.
pub fn user_dir(processor_id: &str) -> Option<PathBuf> {
    user_root().map(|root| root.join(folder_name(processor_id)))
}

/// A file or folder name made from free text: letters, digits, `-`, `_`, `.`
/// and spaces stay, everything else becomes `_`.
pub fn folder_name(text: &str) -> String {
    let cleaned: String = text
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_' | '.' | ' ') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches('.').to_owned();
    if cleaned.is_empty() {
        "preset".to_owned()
    } else {
        cleaned
    }
}

/// Whether `path` names a preset file.
pub fn is_preset(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case(EXTENSION))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_names_are_safe() {
        assert_eq!(folder_name("au:aufx:dely:appl"), "au_aufx_dely_appl");
        assert_eq!(folder_name("../x"), "_x");
        assert_eq!(folder_name("  "), "preset");
        assert_eq!(folder_name("Warm Pad 2"), "Warm Pad 2");
    }

    #[test]
    fn recognizes_extension_in_any_case() {
        assert!(is_preset(Path::new("a/B.OSPRESET")));
        assert!(!is_preset(Path::new("a/b.wav")));
    }
}
