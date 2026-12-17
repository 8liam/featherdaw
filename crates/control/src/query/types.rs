//! The `Query` enum.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{AutomationId, MixerTrackIndex, PatternId};

/// One read of the open project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "query", rename_all = "snake_case", deny_unknown_fields)]
pub enum Query {
    /// Song settings and item counts.
    Info,
    /// Compact summary of the whole project.
    Snapshot,
    /// Every note of one pattern.
    Pattern {
        /// Pattern id, from project_snapshot or the create_pattern result.
        #[schemars(with = "u32")]
        pattern: PatternId,
    },
    /// One mixer track with its effects and saved parameter values.
    MixerTrack {
        /// Mixer track index: 0 is master, inserts are 1 to 32.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
    },
    /// One automation envelope with its points.
    Automation {
        /// Automation id, from project_snapshot or the create_automation result.
        #[schemars(with = "u32")]
        automation: AutomationId,
    },
    /// Every MIDI controller link.
    ControllerLinks,
    /// Hit density per pattern and lane, and what plays in each song
    /// section.
    PatternStats {
        /// Only this pattern; omit for every pattern.
        #[serde(default)]
        #[schemars(with = "Option<u32>")]
        pattern: Option<PatternId>,
        /// Count only lanes of channels that look like drums.
        #[serde(default)]
        drum_only: bool,
    },
}
