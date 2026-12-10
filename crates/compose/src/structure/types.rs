//! Song plan types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::time::{Bpm, Tick};

use crate::genre::Genre;

/// The role of a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum SectionKind {
    Intro,
    Verse,
    Build,
    Drop,
    Chorus,
    Break,
    Outro,
}

/// A part to place as a clip.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum Element {
    Drums,
    Percussion,
    Bass,
    Chords,
    Melody,
    Arp,
    Riser,
}

/// One section of the plan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Section {
    /// Role of the section.
    pub kind: SectionKind,
    /// First bar, from zero.
    pub start_bar: u32,
    /// Length in bars.
    pub bars: u32,
    /// Clip start in ticks.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// Clip length in ticks.
    #[schemars(with = "u64")]
    pub length: Tick,
    /// Energy 0.0 ..= 1.0 as the section begins.
    pub energy_start: f32,
    /// Energy as it ends. Ramp between the two.
    pub energy_end: f32,
    /// Parts that should play.
    pub elements: Vec<Element>,
}

/// A full arrangement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SongPlan {
    /// Genre of the plan.
    pub genre: Genre,
    /// Suggested tempo.
    #[schemars(with = "f64")]
    pub bpm: Bpm,
    /// Length of the whole song.
    pub total_bars: u32,
    /// Sections in order.
    pub sections: Vec<Section>,
}
