//! Wire forms of performance mode: slots, launch grid and launch requests.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{ChannelId, LaunchMode, LaunchQuantize, PatternId, PlaylistTrackId, Tick};

/// When a launch or stop takes effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LaunchQuantizeSpec {
    /// At once.
    Off,
    /// Next beat.
    Beat,
    /// Next bar.
    Bar,
    /// Next even bar.
    TwoBars,
    /// Next fourth bar.
    FourBars,
}

/// How a launch slot reacts to a press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LaunchModeSpec {
    /// Loops until something else stops it.
    Trigger,
    /// Loops while held.
    Gate,
    /// Starts on one press, stops on the next.
    Toggle,
}

/// What to put in a launch slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum LaunchContentSpec {
    /// Loop a pattern.
    Pattern {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Loop length in ticks; defaults to the pattern's.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        length: Option<Tick>,
    },
    /// Loop an audio file.
    Audio {
        /// Absolute path to an audio file.
        sample: PathBuf,
        /// Loop length in ticks; defaults to the file's, in whole beats.
        #[serde(default)]
        #[schemars(with = "Option<u64>")]
        length: Option<Tick>,
    },
    /// Stop the track when pressed.
    Stop,
}

/// What a launch slot holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LaunchContentView {
    /// A pattern.
    Pattern {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
        /// Loop length in ticks, when set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u64>")]
        length: Option<Tick>,
    },
    /// An audio clip.
    Audio {
        /// Audio clip channel id.
        #[schemars(with = "u32")]
        channel: ChannelId,
        /// Loop length in ticks, when set.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        #[schemars(with = "Option<u64>")]
        length: Option<Tick>,
    },
    /// Stops the track.
    Stop,
}

/// One filled launch slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct LaunchSlotView {
    /// Playlist track id.
    #[schemars(with = "u32")]
    pub track: PlaylistTrackId,
    /// Scene row, from 0.
    pub scene: u8,
    /// What it plays.
    pub content: LaunchContentView,
    /// Reaction to a press.
    pub mode: LaunchModeSpec,
    /// MIDI key that presses it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<u8>,
}

/// Performance mode and its filled slots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct PerformanceView {
    /// Launched clips play instead of the pattern or song.
    pub enabled: bool,
    /// Launch grid.
    pub quantize: LaunchQuantizeSpec,
    /// Filled slots by track, then scene.
    pub slots: Vec<LaunchSlotView>,
}

/// What a `launch` request does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LaunchAction {
    /// Press a slot, or the whole scene without a track.
    Press,
    /// Let go of a slot or scene, which stops gate slots.
    Release,
    /// Stop a track, or all without a track.
    Stop,
    /// Start recording launches.
    Record,
    /// End the recording and add its clips to the playlist.
    EndRecord,
}

impl From<LaunchQuantizeSpec> for LaunchQuantize {
    fn from(spec: LaunchQuantizeSpec) -> Self {
        match spec {
            LaunchQuantizeSpec::Off => Self::Off,
            LaunchQuantizeSpec::Beat => Self::Beat,
            LaunchQuantizeSpec::Bar => Self::Bar,
            LaunchQuantizeSpec::TwoBars => Self::TwoBars,
            LaunchQuantizeSpec::FourBars => Self::FourBars,
        }
    }
}

impl From<LaunchQuantize> for LaunchQuantizeSpec {
    fn from(quantize: LaunchQuantize) -> Self {
        match quantize {
            LaunchQuantize::Off => Self::Off,
            LaunchQuantize::Beat => Self::Beat,
            LaunchQuantize::Bar => Self::Bar,
            LaunchQuantize::TwoBars => Self::TwoBars,
            LaunchQuantize::FourBars => Self::FourBars,
        }
    }
}

impl From<LaunchModeSpec> for LaunchMode {
    fn from(spec: LaunchModeSpec) -> Self {
        match spec {
            LaunchModeSpec::Trigger => Self::Trigger,
            LaunchModeSpec::Gate => Self::Gate,
            LaunchModeSpec::Toggle => Self::Toggle,
        }
    }
}

impl From<LaunchMode> for LaunchModeSpec {
    fn from(mode: LaunchMode) -> Self {
        match mode {
            LaunchMode::Trigger => Self::Trigger,
            LaunchMode::Gate => Self::Gate,
            LaunchMode::Toggle => Self::Toggle,
        }
    }
}
