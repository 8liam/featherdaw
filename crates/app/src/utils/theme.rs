//! The color theme in the settings file. Self-contained, so `tests/theme.rs`
//! can run it in its own process.

use studio_core::ThemeChoice;
use studio_project::{ProjectError, update_settings};

/// Keeps `theme` for the next launch.
pub(crate) fn save_theme(theme: ThemeChoice) -> Result<(), ProjectError> {
    update_settings(|settings| settings.theme = theme)
}
