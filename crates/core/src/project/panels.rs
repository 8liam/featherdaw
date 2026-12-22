//! Panel geometry, saved so that older builds still open the file.
//!
//! A build that does not know a panel kind fails on the whole file when it
//! meets one in `panels`. Kinds added after the first six therefore go into
//! `more_panels`, which those builds skip as an unknown field. Kinds this
//! build does not know are skipped there too.

use serde::{Deserialize, Deserializer, Serialize};

use super::types::{PanelGeometry, PanelKind};

/// Geometry of all panels.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(
    from = "SavedPanels<PanelGeometry>",
    into = "SavedPanels<PanelGeometry>"
)]
pub struct PanelLayout {
    /// One entry per panel.
    pub panels: Vec<PanelGeometry>,
}

/// Something saved for one panel.
pub trait PanelEntry {
    /// The panel it is about.
    fn kind(&self) -> PanelKind;
}

impl PanelEntry for PanelGeometry {
    fn kind(&self) -> PanelKind {
        self.kind
    }
}

impl PanelEntry for PanelKind {
    fn kind(&self) -> PanelKind {
        *self
    }
}

impl PanelKind {
    /// Whether every build can read this kind in `panels`. New kinds belong
    /// with `PitchEditor`.
    fn in_every_build(self) -> bool {
        match self {
            Self::Playlist
            | Self::ChannelRack
            | Self::PianoRoll
            | Self::Mixer
            | Self::Browser
            | Self::AudioEditor => true,
            Self::PitchEditor | Self::Performance => false,
        }
    }
}

/// How entries for panels are written to a file.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(bound(deserialize = "T: Deserialize<'de>"))]
pub struct SavedPanels<T> {
    /// Entries every build can read.
    panels: Vec<T>,
    /// Entries of newer panels.
    #[serde(
        default = "Vec::new",
        skip_serializing_if = "Vec::is_empty",
        deserialize_with = "known"
    )]
    more_panels: Vec<T>,
}

impl<T: PanelEntry> From<Vec<T>> for SavedPanels<T> {
    fn from(entries: Vec<T>) -> Self {
        let (panels, more_panels) = entries
            .into_iter()
            .partition(|entry| entry.kind().in_every_build());
        Self {
            panels,
            more_panels,
        }
    }
}

impl<T> From<SavedPanels<T>> for Vec<T> {
    fn from(saved: SavedPanels<T>) -> Self {
        let mut entries = saved.panels;
        entries.extend(saved.more_panels);
        entries
    }
}

impl From<PanelLayout> for SavedPanels<PanelGeometry> {
    fn from(layout: PanelLayout) -> Self {
        layout.panels.into()
    }
}

impl From<SavedPanels<PanelGeometry>> for PanelLayout {
    fn from(saved: SavedPanels<PanelGeometry>) -> Self {
        Self {
            panels: saved.into(),
        }
    }
}

/// An entry, or one only a newer build understands.
#[derive(Deserialize)]
#[serde(untagged)]
enum Entry<T> {
    Known(T),
    Unknown(serde::de::IgnoredAny),
}

fn known<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Vec<T>, D::Error> {
    let entries = Vec::<Entry<T>>::deserialize(deserializer)?;
    Ok(entries
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Known(entry) => Some(entry),
            Entry::Unknown(_) => None,
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Project;

    /// The panel types as they were before the pitch editor.
    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    enum OldKind {
        Playlist,
        ChannelRack,
        PianoRoll,
        Mixer,
        Browser,
        AudioEditor,
    }

    #[derive(Debug, Deserialize)]
    #[allow(dead_code)]
    struct OldGeometry {
        kind: OldKind,
        visible: bool,
    }

    #[derive(Debug, Deserialize)]
    struct OldLayout {
        panels: Vec<OldGeometry>,
    }

    #[test]
    fn older_builds_read_a_project_with_the_pitch_editor_open() {
        let mut project = Project::new_default();
        for panel in &mut project.panels.panels {
            panel.visible = true;
        }
        let json = serde_json::to_value(&project).unwrap();
        let old: OldLayout = serde_json::from_value(json["panels"].clone()).unwrap();
        assert_eq!(old.panels.len(), project.panels.panels.len() - 2);
        assert_eq!(serde_json::from_value::<Project>(json).unwrap(), project);
    }

    #[test]
    fn reads_the_pitch_editor_in_either_list_and_skips_later_kinds() {
        let panel = |kind| {
            serde_json::json!({
                "kind": kind, "x": 0, "y": 0, "width": 1, "height": 1, "visible": true
            })
        };
        let layout: PanelLayout = serde_json::from_value(serde_json::json!({
            "panels": [panel("Mixer"), panel("PitchEditor")],
            "more_panels": [panel("Hologram")],
        }))
        .unwrap();
        let kinds: Vec<PanelKind> = layout.panels.iter().map(PanelEntry::kind).collect();
        assert_eq!(kinds, [PanelKind::Mixer, PanelKind::PitchEditor]);
    }
}
