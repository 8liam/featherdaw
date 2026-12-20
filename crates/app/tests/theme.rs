//! The theme is kept without losing other settings. Runs in its own process,
//! so no other test writes the settings file at the same time.

#![allow(clippy::unwrap_used, reason = "test")]

#[path = "../src/utils/theme.rs"]
mod theme;

use studio_core::ThemeChoice;
use studio_project::{load_settings, save_settings};

#[test]
fn the_theme_is_kept_with_the_other_settings() {
    studio_utils::paths::isolate_config_dir();
    let mut settings = load_settings().unwrap();
    assert_eq!(settings.theme, ThemeChoice::Dark);
    settings.star_prompt_shown = true;
    save_settings(&settings).unwrap();
    for choice in ThemeChoice::ALL {
        theme::save_theme(choice).unwrap();
        let kept = load_settings().unwrap();
        assert_eq!(kept.theme, choice);
        assert!(kept.star_prompt_shown);
    }
}
