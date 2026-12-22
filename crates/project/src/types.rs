//! Public project layer types.

use std::collections::VecDeque;
use std::path::PathBuf;

use serde::{Deserialize, Deserializer, Serialize};
use studio_core::{DEFAULT_PANELS, Edit, EditLabel, PanelKind, Project, SampleId, ThemeChoice};

use crate::config::{DEFAULT_BROWSER_WIDTH, DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE};

/// Undo and redo stacks.
#[derive(Debug)]
pub struct History {
    pub(crate) undo: VecDeque<(EditLabel, Edit)>,
    pub(crate) redo: VecDeque<(EditLabel, Edit)>,
    pub(crate) last_was_undo: bool,
    /// Undo depth at which the project matches its file, or `None` once no
    /// undo or redo can get back there.
    pub(crate) clean: Option<usize>,
}

impl Default for History {
    /// Empty stacks on a project that matches its file.
    fn default() -> Self {
        Self {
            undo: VecDeque::new(),
            redo: VecDeque::new(),
            last_was_undo: false,
            clean: Some(0),
        }
    }
}

/// A project read from disk.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedProject {
    /// The project.
    pub project: Project,
    /// Samples whose files were not found.
    pub missing_samples: Vec<SampleId>,
}

/// Audio device preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    /// Output device. `None` is the system default.
    pub device_name: Option<String>,
    /// Input device. `None` is the system default.
    pub input_device_name: Option<String>,
    /// Enabled MIDI port IDs. `None` opens all available ports.
    pub midi_inputs: Option<Vec<String>>,
    /// Buffer size.
    pub buffer_frames: u32,
    /// Sample rate.
    pub sample_rate: u32,
    /// Round-trip correction for recorded input, in microseconds, on top of
    /// the latency the devices report. Positive when takes land late; within
    /// `RECORD_OFFSET_US_RANGE`.
    pub record_offset_us: i32,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            device_name: None,
            input_device_name: None,
            midi_inputs: None,
            buffer_frames: DEFAULT_BUFFER_FRAMES,
            sample_rate: DEFAULT_SAMPLE_RATE,
            record_offset_us: 0,
        }
    }
}

/// Settings kept between launches.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    /// Audio preferences.
    pub audio: AudioSettings,
    /// Most recent first.
    pub recent_files: Vec<PathBuf>,
    /// Browser width in pixels.
    pub browser_width: f32,
    /// Panels to show when starting a new session, saved as in
    /// `studio_core::SavedPanels`. Older settings without any use the
    /// defaults.
    #[serde(flatten, with = "open_panels")]
    pub panels: Vec<PanelKind>,
    /// Whether the one-time request for a GitHub star was shown.
    pub star_prompt_shown: bool,
    /// Color theme. A value this version does not know reads as the default.
    #[serde(deserialize_with = "theme_or_default")]
    pub theme: ThemeChoice,
    /// Global controller links, FL's links kept between projects. A project
    /// link on the same control overrides one. Older settings have none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub controller_links: Vec<studio_core::ControllerLink>,
    /// Whether plugins without a sandbox setting of their own run in a helper
    /// process. Older settings read as off.
    pub sandbox_plugins: bool,
}

/// The panel list of the settings file, which older builds must still read.
mod open_panels {
    use super::{AppSettings, Deserialize, Deserializer, PanelKind, Serialize};
    use serde::Serializer;
    use studio_core::SavedPanels;

    pub(super) fn serialize<S: Serializer>(
        panels: &[PanelKind],
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        SavedPanels::from(panels.to_vec()).serialize(serializer)
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Vec<PanelKind>, D::Error> {
        let saved = Option::<SavedPanels<PanelKind>>::deserialize(deserializer)?;
        Ok(saved.map_or_else(|| AppSettings::default().panels, Into::into))
    }
}

fn theme_or_default<'de, D: Deserializer<'de>>(deserializer: D) -> Result<ThemeChoice, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(ThemeChoice::deserialize(&value).unwrap_or_else(|error| {
        tracing::warn!(%error, "unknown theme in settings, using the default");
        ThemeChoice::default()
    }))
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            audio: AudioSettings::default(),
            recent_files: Vec::new(),
            browser_width: DEFAULT_BROWSER_WIDTH,
            panels: DEFAULT_PANELS
                .iter()
                .filter(|panel| panel.visible)
                .map(|panel| panel.kind)
                .collect(),
            star_prompt_shown: false,
            theme: ThemeChoice::default(),
            controller_links: Vec::new(),
            sandbox_plugins: false,
        }
    }
}
