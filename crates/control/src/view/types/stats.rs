//! Groove density views returned by the pattern stats query.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{ChannelId, PatternId, Tick};

/// Hit counts and density of every pattern and of every song section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PatternStatsView {
    /// Ticks in one bar.
    #[schemars(with = "u64")]
    pub ticks_per_bar: Tick,
    /// Ticks in one step (a sixteenth).
    #[schemars(with = "u64")]
    pub ticks_per_step: Tick,
    /// Whether only drum lanes were counted.
    pub drum_only: bool,
    /// One entry per pattern, in selector order.
    pub patterns: Vec<PatternStats>,
    /// Song sections: marker ranges, or blocks of bars when there are no
    /// markers. Empty when the playlist has no clips.
    pub sections: Vec<SectionStats>,
}

/// Density of one pattern over its own length.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PatternStats {
    /// Pattern id.
    #[schemars(with = "u32")]
    pub id: PatternId,
    /// Display name.
    pub name: String,
    /// Length in ticks.
    #[schemars(with = "u64")]
    pub length: Tick,
    /// Whole bars the length covers, at least one.
    pub bars: u32,
    /// Unmuted notes of every counted lane.
    pub hits: u32,
    /// Hits of every counted lane, per bar.
    pub hits_per_bar: HitsPerBar,
    /// Hits that start on the same tick as a hit in another lane.
    pub overlaps: OverlapStats,
    /// One entry per counted lane.
    pub lanes: Vec<LaneStats>,
}

/// Hit count spread over bars. Empty bars count.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct HitsPerBar {
    /// Average.
    pub mean: f32,
    /// Fewest in one bar.
    pub min: u32,
    /// Most in one bar.
    pub max: u32,
}

/// Velocity of a lane's hits, 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct VelocityStats {
    /// Average.
    pub mean: f32,
    /// Population standard deviation: 0 means every hit is the same.
    pub spread: f32,
    /// Softest.
    pub min: f32,
    /// Hardest.
    pub max: f32,
}

/// Hits that land together across lanes.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct OverlapStats {
    /// Ticks where two or more lanes start a hit.
    pub stacked_ticks: u32,
    /// `stacked_ticks` per bar.
    pub per_bar: f32,
    /// Most lanes that start a hit on one tick.
    pub max_lanes: u32,
}

/// How often a lane hits one step of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StepCount {
    /// Step inside the bar, from 0.
    pub step: u32,
    /// Hits on that step over the whole pattern.
    pub hits: u32,
}

/// Density of one channel's lane in a pattern.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LaneStats {
    /// Channel id.
    #[schemars(with = "u32")]
    pub channel: ChannelId,
    /// Channel name.
    pub name: String,
    /// Whether the channel looks like a drum (name or sample file).
    pub drum: bool,
    /// Unmuted notes inside the pattern length.
    pub hits: u32,
    /// Hits per bar.
    pub hits_per_bar: HitsPerBar,
    /// Velocity of the hits; null without hits.
    pub velocity: Option<VelocityStats>,
    /// Most used steps of the bar, most hits first.
    pub common_steps: Vec<StepCount>,
}

/// What plays in one stretch of the song.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SectionStats {
    /// Marker name; null for the stretch before the first marker and for
    /// bar blocks.
    pub name: Option<String>,
    /// First tick.
    #[schemars(with = "u64")]
    pub start: Tick,
    /// First tick after.
    #[schemars(with = "u64")]
    pub end: Tick,
    /// Song seconds at `start`, following tempo automation.
    pub start_secs: f64,
    /// Song seconds at `end`.
    pub end_secs: f64,
    /// Length in bars.
    pub bars: f32,
    /// Counted hits per bar, every element together.
    pub hits_per_bar: f32,
    /// Hits of drum channels per bar.
    pub drum_hits_per_bar: f32,
    /// Patterns with a clip in the section.
    pub patterns: Vec<String>,
    /// Audio clip channels with a clip in the section.
    pub audio: Vec<String>,
    /// Channels that hit in the section, most hits first.
    pub elements: Vec<SectionElement>,
}

/// One channel's hits in a section.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SectionElement {
    /// Channel id.
    #[schemars(with = "u32")]
    pub channel: ChannelId,
    /// Channel name.
    pub name: String,
    /// Whether the channel looks like a drum.
    pub drum: bool,
    /// Hits in the section.
    pub hits: u32,
    /// Hits per bar.
    pub hits_per_bar: f32,
}
