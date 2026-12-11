//! What the running app shows: the `describe_ui` view.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{ChannelId, PatternId, Tick};

use crate::model::{PanelSpec, PlayModeSpec};

/// The app's selection, panels and transport, so a client can act on what
/// the user sees. Only the running app answers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct UiView {
    /// Pattern the channel rack and piano roll show, and the one pattern
    /// mode loops.
    #[schemars(with = "u32")]
    pub current_pattern: PatternId,
    /// Name of that pattern, or null if it no longer exists.
    pub current_pattern_name: Option<String>,
    /// Selected channels in rack order. The piano roll edits the first one.
    #[schemars(with = "Vec<u32>")]
    pub selected_channels: Vec<ChannelId>,
    /// Open panels, in the order playlist, channel_rack, piano_roll, mixer,
    /// browser. Which one has the keyboard focus is not tracked.
    pub open_panels: Vec<PanelSpec>,
    /// Pattern or song playback.
    pub play_mode: PlayModeSpec,
    /// Whether the transport is running, as of the engine's last poll.
    pub playing: bool,
    /// Playhead position in ticks (96 per quarter note), as of the last poll.
    #[schemars(with = "u64")]
    pub playhead: Tick,
    /// Tempo playing now after tempo automation, in beats per minute.
    pub tempo_bpm: f64,
}
