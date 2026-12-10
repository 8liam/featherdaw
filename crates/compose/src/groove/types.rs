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
}

/// One voice's steps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LaneSteps {
    /// The drum voice, usually one sampler channel each.
    pub lane: DrumLane,
    /// One entry per step: velocity 0.0 ..= 1.0, where 0 is a rest.
    pub velocities: Vec<f32>,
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
}

/// How far to loosen notes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Humanize {
    /// Seed for the random offsets.
    pub seed: u64,
    /// Largest start offset either way, in ticks.
    #[serde(default)]
    pub timing_ticks: u32,
    /// Largest velocity change either way, 0.0 ..= 1.0.
    #[serde(default)]
    pub velocity: f32,
}
