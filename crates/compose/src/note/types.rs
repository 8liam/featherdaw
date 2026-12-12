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
}
