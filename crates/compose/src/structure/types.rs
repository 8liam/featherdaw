//! Song plan types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::time::{Bpm, Tick};

use crate::genre::Genre;
use crate::melody::BassRhythm;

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

/// An arrangement move inside a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MoveKind {
    /// Drums stop; everything else plays.
    DrumCut,
    /// Every part stops: a silent gap, often followed by a delayed vocal chop.
    Pause,
    /// The melody drops out, such as half a beat before a drop.
    MelodyMute,
    /// Low-pass the mix and add a big reverb, as a drumless bridge.
    Underwater,
    /// The snare pattern switches to a four-on-the-floor clap.
    ClapSwitch,
}

/// One arrangement move, placed on the timeline.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SectionMove {
    /// What happens.
    pub kind: MoveKind,
    /// Bar from the section start, from zero.
    pub bar: u32,
    /// Sixteenth step in that bar where it starts.
    pub step: u32,
    /// Length in sixteenth steps.
    pub steps: u32,
    /// Start in ticks from the song start.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// Length in ticks.
    #[schemars(with = "u64")]
    pub length: Tick,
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
    /// Parts that start here, against the section before.
    #[serde(default)]
    pub entering: Vec<Element>,
    /// Parts of the section before that stop here.
    #[serde(default)]
    pub exiting: Vec<Element>,
    /// The drums should play a fill in the last bar, into a section with drums.
    #[serde(default)]
    pub fill_at_end: bool,
    /// A crash should mark the first beat: a chorus or drop, or drums returning.
    #[serde(default)]
    pub crash_at_start: bool,
    /// Bass rhythm for this section, for genres that alternate it (jerk
    /// stabs, then 808). Pass it to `bassline` as `rhythm`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bass: Option<BassRhythm>,
    /// Cuts, pauses and other arrangement moves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub moves: Vec<SectionMove>,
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
    /// Energy 0.0 ..= 1.0 of every bar, ramping across each section. Use it to
    /// scale velocities, filter cutoffs or the number of layers.
    pub energy: Vec<f32>,
}
