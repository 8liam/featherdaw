//! The color theme in the settings file. Self-contained, so `tests/theme.rs`
//! can run it in its own process.

use studio_core::ThemeChoice;
use studio_project::{ProjectError, load_settings, save_settings};

/// Keeps `theme` for the next launch.
pub(crate) fn save_theme(theme: ThemeChoice) -> Result<(), ProjectError> {
    let mut settings = load_settings()?;
    if settings.theme == theme {
        return Ok(());
    }
    settings.theme = theme;
    save_settings(&settings)
}
