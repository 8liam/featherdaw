//! Loop recording takes: the passes of one recording, one of them active.

use serde::{Deserialize, Serialize};

use super::types::PatternLane;
use crate::ids::{ClipId, PatternId, TakeGroupId};

/// The passes of one loop recording. Exactly one take is active: its notes
/// are in the pattern, or its clip is the unmuted one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TakeGroup {
    /// Stable id.
    pub id: TakeGroupId,
    /// Index of the active take.
    pub active: u32,
    /// What the takes hold.
    pub source: TakeSource,
}

/// What a group's takes hold.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum TakeSource {
    /// Notes recorded into a pattern, one entry per pass.
    Notes {
        /// The pattern the passes were recorded into.
        pattern: PatternId,
        /// Per pass, the full lanes of the recorded channels. The active
        /// one is a stale copy; the pattern holds its live notes.
        takes: Vec<NoteTake>,
    },
    /// Audio clips, one per pass, stacked on separate playlist tracks.
    Audio {
        /// Per pass, its clip. Missing clips are skipped.
        clips: Vec<ClipId>,
    },
}

/// The notes of one pass, as lanes of the recorded channels.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct NoteTake {
    /// One lane per recorded channel, sorted by channel id.
    pub lanes: Vec<PatternLane>,
}

impl TakeGroup {
    /// Number of takes.
    pub fn len(&self) -> usize {
        match &self.source {
            TakeSource::Notes { takes, .. } => takes.len(),
            TakeSource::Audio { clips } => clips.len(),
        }
    }

    /// Whether the group has no takes.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
