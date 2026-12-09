//! What a scan finds in a plugin file.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use studio_plugin::config::{AU_PREFIX, CLAP_PREFIX, VST3_PREFIX};
use studio_plugin::{ProcessorId, ProcessorInfo, ProcessorKind};

/// A plugin format the app can host.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PluginFormat {
    /// CLAP.
    Clap,
    /// VST3.
    Vst3,
    /// Audio Unit (version 2 API), macOS only.
    Au,
}

impl PluginFormat {
    /// Every format, in menu order.
    pub const ALL: [Self; 3] = [Self::Clap, Self::Vst3, Self::Au];

    /// Prefix of the processor ids of this format.
    pub const fn prefix(self) -> &'static str {
        match self {
            Self::Clap => CLAP_PREFIX,
            Self::Vst3 => VST3_PREFIX,
            Self::Au => AU_PREFIX,
        }
    }

    /// Name shown in menus.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Clap => "CLAP",
            Self::Vst3 => "VST3",
            Self::Au => "Audio Unit",
        }
    }

    /// The format of a processor id, or `None` for built-ins.
    pub fn of_id(id: &ProcessorId) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|format| id.as_str().starts_with(format.prefix()))
    }

    /// Short name used on the command line and in the scan cache.
    pub const fn key(self) -> &'static str {
        match self {
            Self::Clap => "clap",
            Self::Vst3 => "vst3",
            Self::Au => "au",
        }
    }

    /// The format named by `key`.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|format| format.key() == key)
    }
}

/// Instrument or effect, as saved in the scan cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PluginKind {
    /// Makes sound from notes.
    Instrument,
    /// Processes audio.
    Effect,
}

impl From<PluginKind> for ProcessorKind {
    fn from(kind: PluginKind) -> Self {
        match kind {
            PluginKind::Instrument => Self::Instrument,
            PluginKind::Effect => Self::Effect,
        }
    }
}

/// One plugin class found by a scan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PluginDescriptor {
    /// Format.
    pub format: PluginFormat,
    /// The format's own id: CLAP id, VST3 class id in hex, or the AU
    /// `type:subtype:manufacturer` codes.
    pub format_id: String,
    /// Display name.
    pub name: String,
    /// Maker.
    pub vendor: String,
    /// Version text, possibly empty.
    pub version: String,
    /// Instrument or effect.
    pub kind: PluginKind,
    /// Bundle or file the plugin was loaded from. Empty for Audio Units,
    /// which the system finds by their codes.
    pub path: PathBuf,
}

impl PluginDescriptor {
    /// Id saved in projects: the format prefix plus the format's own id.
    pub fn processor_id(&self) -> ProcessorId {
        ProcessorId::new(format!("{}{}", self.format.prefix(), self.format_id))
    }

    /// What the registry shows for this plugin.
    pub fn info(&self) -> ProcessorInfo {
        ProcessorInfo {
            id: self.processor_id(),
            name: self.name.clone(),
            vendor: self.vendor.clone(),
            kind: self.kind.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_carry_the_format_prefix() {
        let descriptor = PluginDescriptor {
            format: PluginFormat::Clap,
            format_id: "org.example.gain".into(),
            name: "Gain".into(),
            vendor: "Example".into(),
            version: String::new(),
            kind: PluginKind::Effect,
            path: PathBuf::from("/x.clap"),
        };
        let id = descriptor.processor_id();
        assert_eq!(id.as_str(), "clap:org.example.gain");
        assert_eq!(PluginFormat::of_id(&id), Some(PluginFormat::Clap));
        assert_eq!(
            PluginFormat::of_id(&ProcessorId::new("openstudio.synth")),
            None
        );
        let json = serde_json::to_string(&descriptor).unwrap_or_default();
        let back: Option<PluginDescriptor> = serde_json::from_str(&json).ok();
        assert_eq!(back, Some(descriptor));
    }
}
