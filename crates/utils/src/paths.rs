//! Config and cache directories, with environment overrides.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use crate::config::{APP_DIR_NAME, CACHE_DIR_ENV, CONFIG_DIR_ENV, OLD_APP_DIR_NAME};

// Set once per process by `isolate_config_dir`; wins over the environment.
static CONFIG_DIR_OVERRIDE: OnceLock<PathBuf> = OnceLock::new();

/// Why a config or cache directory could not be provided.
#[derive(Debug, thiserror::Error)]
pub enum PathsError {
    /// The platform reports no base directory and no override is set.
    #[error("no platform directory is available; set {0}")]
    NoBaseDir(&'static str),
    /// The directory could not be created.
    #[error("could not create directory {path}: {source}")]
    Create {
        /// Directory that failed.
        path: PathBuf,
        /// Underlying error.
        source: std::io::Error,
    },
}

/// Directory for settings and the library list. Created if missing.
pub fn config_dir() -> Result<PathBuf, PathsError> {
    let override_dir = CONFIG_DIR_OVERRIDE
        .get()
        .map(|path| path.clone().into_os_string());
    let override_dir = override_dir
        .or_else(|| std::env::var_os(CONFIG_DIR_ENV))
        .filter(|value| !value.is_empty());
    let base = dirs::config_dir();
    if let (None, Some(base)) = (&override_dir, &base)
        && let Err(error) = copy_old_config(base)
    {
        tracing::warn!(%error, "could not copy the openstudio settings");
    }
    prepare(override_dir, base, CONFIG_DIR_ENV)
}

/// Copies the settings saved under the app's old name, once. The old folder
/// stays, since projects can hold absolute paths into it.
fn copy_old_config(base: &Path) -> std::io::Result<()> {
    let (old, new) = (base.join(OLD_APP_DIR_NAME), base.join(APP_DIR_NAME));
    if new.exists() || !old.is_dir() {
        return Ok(());
    }
    // Copy beside the target and rename, so a half-done copy is never used.
    let partial = base.join(format!("{APP_DIR_NAME}.copy-{}", std::process::id()));
    let copied = copy_dir(&old, &partial).and_then(|()| std::fs::rename(&partial, &new));
    if copied.is_err() {
        let _ = std::fs::remove_dir_all(&partial);
        // The app and the MCP server can start together; the first copy wins.
        if new.is_dir() {
            return Ok(());
        }
    }
    copied
}

/// Copies files and folders. Skips links and the control socket.
fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Points `config_dir` at a fresh directory for the rest of the process, so
/// tests that save projects or add library folders never touch the user's
/// settings. Later calls keep the first directory. Returns it.
///
/// The directory sits in the system temp dir and is not removed on exit.
///
/// # Panics
///
/// When the directory cannot be created.
#[cfg(feature = "test-support")]
#[allow(
    clippy::panic,
    reason = "test support; going on could touch real settings"
)]
pub fn isolate_config_dir() -> &'static std::path::Path {
    CONFIG_DIR_OVERRIDE.get_or_init(|| match new_test_config_dir() {
        Ok(path) => path,
        Err(error) => panic!("could not create a test config directory: {error}"),
    })
}

/// Creates an empty directory no other process has used. The name is not the
/// process id: ids are reused, and an old directory still holds the settings
/// an earlier test run saved.
#[cfg(any(test, feature = "test-support"))]
fn new_test_config_dir() -> std::io::Result<PathBuf> {
    tempfile::Builder::new()
        .prefix(crate::config::TEST_CONFIG_DIR_PREFIX)
        .tempdir()
        .map(tempfile::TempDir::keep)
}

/// Directory for the peak cache. Created if missing.
pub fn cache_dir() -> Result<PathBuf, PathsError> {
    prepare(
        std::env::var_os(CACHE_DIR_ENV),
        dirs::cache_dir(),
        CACHE_DIR_ENV,
    )
}

fn resolve(override_dir: Option<OsString>, base: Option<PathBuf>) -> Option<PathBuf> {
    override_dir
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| base.map(|dir| dir.join(APP_DIR_NAME)))
}

fn prepare(
    override_dir: Option<OsString>,
    base: Option<PathBuf>,
    env_name: &'static str,
) -> Result<PathBuf, PathsError> {
    let path = resolve(override_dir, base).ok_or(PathsError::NoBaseDir(env_name))?;
    std::fs::create_dir_all(&path).map_err(|source| PathsError::Create {
        path: path.clone(),
        source,
    })?;
    tracing::trace!(path = %path.display(), "directory ready");
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_wins() {
        let path = resolve(Some("/a/b".into()), Some("/base".into()));
        assert_eq!(path, Some(PathBuf::from("/a/b")));
    }

    #[test]
    fn empty_override_falls_back_to_base() {
        let path = resolve(Some(OsString::new()), Some("/base".into()));
        assert_eq!(path, Some(PathBuf::from("/base").join(APP_DIR_NAME)));
    }

    #[test]
    fn creates_the_directory() {
        let root = tempfile::tempdir().unwrap();
        let wanted = root.path().join("nested");
        let path = prepare(Some(wanted.clone().into()), None, CONFIG_DIR_ENV).unwrap();
        assert_eq!(path, wanted);
        assert!(path.is_dir());
    }

    #[test]
    fn each_test_config_dir_is_new_and_empty() {
        let first = new_test_config_dir().unwrap();
        std::fs::write(first.join("settings.json"), "stale").unwrap();
        let second = new_test_config_dir().unwrap();
        assert_ne!(first, second);
        assert_eq!(std::fs::read_dir(&second).unwrap().count(), 0);
        std::fs::remove_dir_all(first).unwrap();
        std::fs::remove_dir_all(second).unwrap();
    }

    #[test]
    fn old_settings_are_copied_once_and_kept() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path();
        let (old, new) = (base.join(OLD_APP_DIR_NAME), base.join(APP_DIR_NAME));
        std::fs::create_dir_all(old.join("presets")).unwrap();
        std::fs::write(old.join("settings.json"), "old").unwrap();
        std::fs::write(old.join("presets/Mine.ospreset"), "preset").unwrap();

        copy_old_config(base).unwrap();
        let read = |path: PathBuf| std::fs::read_to_string(path).unwrap();
        assert_eq!(read(new.join("settings.json")), "old");
        assert_eq!(read(new.join("presets/Mine.ospreset")), "preset");
        assert_eq!(read(old.join("settings.json")), "old");

        std::fs::write(new.join("settings.json"), "new").unwrap();
        copy_old_config(base).unwrap();
        assert_eq!(read(new.join("settings.json")), "new");
        assert_eq!(std::fs::read_dir(base).unwrap().count(), 2);
    }

    #[test]
    fn nothing_is_copied_without_old_settings() {
        let root = tempfile::tempdir().unwrap();
        let base = root.path().join("missing");
        copy_old_config(&base).unwrap();
        assert!(!base.exists());
    }

    #[test]
    fn missing_base_is_an_error() {
        let result = prepare(None, None, CONFIG_DIR_ENV);
        assert!(matches!(result, Err(PathsError::NoBaseDir(CONFIG_DIR_ENV))));
    }
}
