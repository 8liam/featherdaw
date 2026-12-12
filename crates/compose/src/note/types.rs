//! The note shape every generator returns.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::time::Tick;

/// A note without a project id. See `into_lane` to put it in a pattern.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ComposedNote {
    /// Start in PPQ ticks from the pattern start.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// Length in PPQ ticks.
    #[schemars(with = "u64")]
    pub length: Tick,
    /// MIDI key.
    pub key: u8,
    /// 0.0 ..= 1.0.
    pub velocity: f32,
    /// Pitch glide into this note, as `write_notes` takes it. Left out when off.
    #[serde(default, skip_serializing_if = "Glide::is_off")]
    pub glide: Glide,
}

/// How a note glides in pitch, FL's Slide and Porta flags.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Glide {
    /// A plain note.
    #[default]
    Off,
    /// Bends the notes already sounding on the channel to this key.
    Slide,
    /// Glides from the previous note's key, as an 808 slide.
    Portamento,
}

impl Glide {
    /// Whether the note plays plainly.
    pub fn is_off(&self) -> bool {
        *self == Self::Off
    }
}
