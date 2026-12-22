//! `settings.json` in the config directory.

use std::collections::HashSet;
use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

use studio_utils::paths::config_dir;

use crate::config::{RECENT_FILES_LIMIT, SETTINGS_FILE};
use crate::error::ProjectError;
use crate::io::save::write_json;
use crate::types::AppSettings;

impl AppSettings {
    /// Moves a project to the front of the recent files list.
    pub fn remember_project(&mut self, path: PathBuf) {
        self.recent_files.insert(0, path);
        self.normalize_recents();
    }

    fn normalize_recents(&mut self) {
        let mut seen = HashSet::new();
        self.recent_files.retain(|path| seen.insert(path.clone()));
        self.recent_files.truncate(RECENT_FILES_LIMIT);
    }
}

/// Reads settings. A missing file gives the defaults.
pub fn load_settings() -> Result<AppSettings, ProjectError> {
    read_from(&config_dir()?.join(SETTINGS_FILE))
}

/// Writes settings.
pub fn save_settings(settings: &AppSettings) -> Result<(), ProjectError> {
    save_to(&config_dir()?.join(SETTINGS_FILE), settings)
}

/// Held across every read, change and write of the settings file, so two
/// changes made at once never drop each other.
static SETTINGS_FILE_LOCK: Mutex<()> = Mutex::new(());

/// Reads the settings, applies `change` and writes them back when it changed
/// something. Use this instead of `load_settings` then `save_settings`.
pub fn update_settings<T>(change: impl FnOnce(&mut AppSettings) -> T) -> Result<T, ProjectError> {
    let _guard = SETTINGS_FILE_LOCK
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let mut settings = load_settings()?;
    let before = settings.clone();
    let result = change(&mut settings);
    if settings != before {
        save_settings(&settings)?;
    }
    Ok(result)
}

fn read_from(path: &Path) -> Result<AppSettings, ProjectError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(AppSettings::default()),
        Err(source) => {
            return Err(ProjectError::Io {
                path: path.to_path_buf(),
                source,
            });
        }
    };
    let mut settings: AppSettings =
        serde_json::from_slice(&bytes).map_err(|source| ProjectError::Json {
            path: path.to_path_buf(),
            source,
        })?;
    settings.normalize_recents();
    Ok(settings)
}

fn save_to(path: &Path, settings: &AppSettings) -> Result<(), ProjectError> {
    let mut settings = settings.clone();
    settings.normalize_recents();
    write_json(path, &settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use studio_core::{PanelKind, ThemeChoice};

    #[test]
    fn defaults_and_settings_round_trip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        let mut settings = read_from(&path).unwrap();
        assert_eq!(settings, AppSettings::default());
        settings.audio.device_name = Some("Speakers".into());
        settings.audio.input_device_name = Some("Microphone".into());
        settings.audio.midi_inputs = Some(vec!["midi-port-1".into()]);
        settings.audio.buffer_frames = 128;
        settings.audio.sample_rate = 44_100;
        settings.browser_width = 320.0;
        settings.panels.push(PanelKind::Mixer);
        settings.panels.push(PanelKind::PitchEditor);
        settings.star_prompt_shown = true;
        settings.remember_project("song.osp".into());
        save_to(&path, &settings).unwrap();
        assert_eq!(read_from(&path).unwrap(), settings);
        // Builds without the pitch editor fail on its name in `panels`.
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        let panels = json["panels"].as_array().unwrap();
        assert!(!panels.contains(&"PitchEditor".into()), "{json}");
        assert_eq!(json["more_panels"], serde_json::json!(["PitchEditor"]));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    #[test]
    fn old_settings_without_visibility_use_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        fs::write(
            &path,
            br#"{"browser_width":310,"audio":{"device_name":"Speakers","sample_rate":48000,"buffer_frames":256}}"#,
        ).unwrap();
        let settings = read_from(&path).unwrap();
        assert_eq!(settings.browser_width, 310.0);
        assert_eq!(settings.panels, AppSettings::default().panels);
        assert_eq!(settings.audio.device_name.as_deref(), Some("Speakers"));
        assert_eq!(settings.audio.input_device_name, None);
        assert_eq!(settings.audio.midi_inputs, None);
        assert!(!settings.star_prompt_shown);
        assert_eq!(settings.theme, ThemeChoice::Dark);
    }

    #[test]
    fn global_controller_links_round_trip_and_old_settings_have_none() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        save_to(&path, &AppSettings::default()).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("controller_links"));
        assert!(read_from(&path).unwrap().controller_links.is_empty());
        let link = studio_core::ControllerLink {
            pickup: true,
            ..studio_core::ControllerLink::cc(
                10,
                studio_core::LinkTarget::Action(studio_core::LinkAction::Transport(
                    studio_core::TransportControl::Stop,
                )),
            )
        };
        let settings = AppSettings {
            controller_links: vec![link],
            ..AppSettings::default()
        };
        save_to(&path, &settings).unwrap();
        assert_eq!(read_from(&path).unwrap().controller_links, vec![link]);
    }

    #[test]
    fn every_theme_round_trips() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        for theme in ThemeChoice::ALL {
            let settings = AppSettings {
                theme,
                ..AppSettings::default()
            };
            save_to(&path, &settings).unwrap();
            assert_eq!(read_from(&path).unwrap().theme, theme);
        }
    }

    #[test]
    fn an_unknown_theme_reads_as_dark_and_keeps_the_other_settings() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(SETTINGS_FILE);
        for theme in [r#""sepia""#, "7", "null", r#"{"a":1}"#] {
            fs::write(
                &path,
                format!(r#"{{"browser_width":310,"star_prompt_shown":true,"theme":{theme}}}"#),
            )
            .unwrap();
            let settings = read_from(&path).unwrap();
            assert_eq!(settings.theme, ThemeChoice::Dark, "{theme}");
            assert_eq!(settings.browser_width, 310.0);
            assert!(settings.star_prompt_shown);
        }
    }

    #[test]
    fn recents_are_unique_bounded_and_most_recent_first() {
        let mut settings = AppSettings::default();
        for n in 0..15 {
            settings.remember_project(format!("{n}.osp").into());
        }
        settings.remember_project("8.osp".into());
        assert_eq!(settings.recent_files.len(), RECENT_FILES_LIMIT);
        assert_eq!(settings.recent_files[0], Path::new("8.osp"));
        assert_eq!(settings.recent_files[1], Path::new("14.osp"));
        assert_eq!(
            settings
                .recent_files
                .iter()
                .filter(|path| *path == Path::new("8.osp"))
                .count(),
            1
        );
    }
}
