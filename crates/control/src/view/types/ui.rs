//! What the running app shows: the `describe_ui` view.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{ChannelId, PatternId, PlaylistTrackId, Tick};

use crate::model::{PanelSpec, PlayModeSpec, ThemeSpec};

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
    /// browser, audio_editor, performance. Which one has the keyboard focus is not tracked.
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
    /// Whether playback records.
    #[serde(default)]
    pub record_armed: bool,
    /// What a recording captures.
    #[serde(default)]
    pub record_filter: RecordFilterView,
    /// File open in the audio editor, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio_editor_file: Option<std::path::PathBuf>,
    /// Whether the audio engine is running and what the master plays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<EngineHealth>,
    /// Launched clips; left out while performance mode is off.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub performance: Option<LaunchesView>,
    /// The color theme.
    pub theme: ThemeView,
}

/// What performance mode is playing, as of the engine's last poll.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LaunchesView {
    /// Whether launches are being recorded into the playlist.
    pub recording: bool,
    /// Tracks that play or wait.
    pub tracks: Vec<LaunchedTrackView>,
}

/// One playlist track of the launch grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LaunchedTrackView {
    /// Playlist track id.
    #[schemars(with = "u32")]
    pub track: PlaylistTrackId,
    /// Scene playing now.
    pub scene: Option<u8>,
    /// What happens next, if anything waits.
    pub queued: Option<QueuedLaunchView>,
}

/// A launch or stop that waits for the grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct QueuedLaunchView {
    /// Scene to launch, or null to stop the track.
    pub scene: Option<u8>,
    /// Playhead tick it takes effect.
    #[schemars(with = "u64")]
    pub at: Tick,
}

/// The app's color theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct ThemeView {
    /// What the user picked.
    pub choice: ThemeSpec,
    /// The theme on screen; differs from the choice only for `system`.
    pub shown: ThemeSpec,
}

/// The running app's audio engine, so silent playback can be told apart
/// from a silent project. Only the running app reports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct EngineHealth {
    /// Output device name, or null when the app runs without audio.
    pub device: Option<String>,
    /// Whether the device asked for audio recently. False means nothing
    /// is heard, whatever the transport shows.
    pub running: bool,
    /// Rate the device runs at, in Hz.
    pub sample_rate: u32,
    /// Milliseconds since the device last asked for audio, or null if it
    /// never did.
    pub last_callback_ms: Option<u64>,
    /// Loudest master channel peak as of the last poll, in dBFS; -160 is
    /// silence.
    pub master_peak_db: f32,
}

/// What a recording captures, as FL's record filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RecordFilterView {
    /// Notes from MIDI inputs and the typing keyboard.
    pub notes: bool,
    /// Audio from the input device into a playlist clip.
    pub audio: bool,
    /// Moves of automatable controls during song playback, into automation
    /// clips (create one if missing; the recorded range is replaced).
    pub automation: bool,
    /// Snap recorded note starts to the grid.
    pub quantize: bool,
    /// Keep each pattern loop pass as its own take.
    pub loop_takes: bool,
}

impl Default for RecordFilterView {
    fn default() -> Self {
        Self {
            notes: true,
            audio: false,
            automation: false,
            quantize: false,
            loop_takes: false,
        }
    }
}
