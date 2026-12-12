//! Groove and humanize types.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::genre::Genre;

/// A drum voice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum DrumLane {
    Kick,
    Snare,
    Clap,
    ClosedHat,
    OpenHat,
    Perc,
    /// Only written when a groove asks for crashes.
    Crash,
}

/// One voice's steps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LaneSteps {
    /// The drum voice, usually one sampler channel each.
    pub lane: DrumLane,
    /// One entry per step: velocity 0.0 ..= 1.0, where 0 is a rest.
    pub velocities: Vec<f32>,
    /// Hits per step for rolls, such as 2 for two 32nds. Empty, 0 or 1 is one
    /// hit.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ratchets: Vec<u8>,
}

/// A drum pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Groove {
    /// Genre it was built for.
    pub genre: Genre,
    /// Pattern length in steps.
    pub steps: u32,
    /// 0.0 is straight; 1.0 delays every second step by half a step.
    pub swing: f32,
    /// Voices that play in this genre.
    pub lanes: Vec<LaneSteps>,
    /// Which of the genre's patterns was used.
    #[serde(default)]
    pub variant: u32,
    /// Bars, from zero, that end in a fill.
    #[serde(default)]
    pub fill_bars: Vec<u32>,
}

/// A reference-derived lane: the chance of a hit on each step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GridLane {
    /// The drum voice. It replaces the genre's lane of that voice.
    pub lane: DrumLane,
    /// Hit probability per sixteenth step, 0.0 ..= 1.0, usually 16 entries for
    /// one bar. Repeats to fill the groove. 1 always plays, 0 never does, and
    /// values between are drawn per bar from the seed; lower values also play
    /// softer.
    pub steps: Vec<f32>,
}

/// What `build_groove` makes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GrooveRequest {
    /// Genre whose patterns, fills and swing to use.
    pub genre: Genre,
    /// Length in sixteenth steps; 16 is one 4/4 bar.
    #[serde(default = "default_steps")]
    pub steps: u32,
    /// Picks the variant, roll figures and grid draws. Same seed, same groove.
    #[serde(default)]
    pub seed: u64,
    /// Which of the genre's patterns to use; defaults to one picked by seed.
    #[serde(default)]
    pub variant: Option<u32>,
    /// Write fills at the end of every 4th and 8th bar when the groove is 4
    /// bars or longer. Defaults to on.
    #[serde(default)]
    pub fills: Option<bool>,
    /// Add a crash lane hit on the first step and after every 8-bar fill.
    #[serde(default)]
    pub crash: bool,
    /// 0.0 straight to 1.0; defaults to the genre's swing.
    #[serde(default)]
    pub swing: Option<f32>,
    /// Explicit per-step probability lanes, for example from a reference track.
    #[serde(default)]
    pub grid: Vec<GridLane>,
}

impl GrooveRequest {
    /// The genre's default groove over `steps`.
    pub fn new(genre: Genre, steps: u32) -> Self {
        Self {
            genre,
            steps,
            seed: 0,
            variant: None,
            fills: None,
            crash: false,
            swing: None,
            grid: Vec::new(),
        }
    }
}

fn default_steps() -> u32 {
    studio_core::config::DEFAULT_PATTERN_STEPS
}

/// How far to loosen notes. Generators apply a subtle genre amount when the
/// caller gives none; `{"timing_ticks": 0, "velocity": 0}` turns it off.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Humanize {
    /// Seed for the random offsets.
    #[serde(default)]
    pub seed: u64,
    /// Largest start offset either way, in ticks.
    #[serde(default)]
    pub timing_ticks: u32,
    /// Largest velocity change either way, 0.0 ..= 1.0.
    #[serde(default)]
    pub velocity: f32,
}
