//! `settings.json` in the config directory.

use crate::error::ProjectError;
use crate::types::AppSettings;

/// Reads settings. A missing file gives the defaults.
pub fn load_settings() -> Result<AppSettings, ProjectError> {
    // STUB(D): read <config_dir>/settings.json.
    Ok(AppSettings::default())
}

/// Writes settings.
pub fn save_settings(_settings: &AppSettings) -> Result<(), ProjectError> {
    // STUB(D): atomic write.
    Err(ProjectError::NotImplemented)
}
