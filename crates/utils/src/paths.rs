//! Config and cache directories, with environment overrides.

use std::ffi::OsString;
use std::path::PathBuf;

use crate::config::{APP_DIR_NAME, CACHE_DIR_ENV, CONFIG_DIR_ENV};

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
    prepare(
        std::env::var_os(CONFIG_DIR_ENV),
        dirs::config_dir(),
        CONFIG_DIR_ENV,
    )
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
        let root = std::env::temp_dir().join(format!("studio-utils-{}", std::process::id()));
        let wanted = root.join("nested");
        let path = prepare(Some(wanted.clone().into()), None, CONFIG_DIR_ENV).unwrap();
        assert_eq!(path, wanted);
        assert!(path.is_dir());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn missing_base_is_an_error() {
        let result = prepare(None, None, CONFIG_DIR_ENV);
        assert!(matches!(result, Err(PathsError::NoBaseDir(CONFIG_DIR_ENV))));
    }
}
