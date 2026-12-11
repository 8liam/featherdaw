//! Wire forms of model enums whose own serde shape is not friendly to clients.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{ChannelId, EffectSlotId, MixerTrackIndex};

/// The project item that owns a processor.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "owner", rename_all = "snake_case")]
pub enum ProcessorOwner {
    /// An instrument channel.
    Channel {
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// An effect slot on a mixer track.
    Effect {
        /// Effect slot id, from add_effect, get_mixer_track or project_snapshot.
        #[schemars(with = "u64")]
        slot: EffectSlotId,
    },
}

/// What an automation envelope drives. Envelope values are knob positions
/// from 0 to 1, mapped onto the target's range.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum AutomationTargetSpec {
    /// Channel volume.
    ChannelVolume {
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Channel pan.
    ChannelPan {
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Channel pitch.
    ChannelPitch {
        /// Channel id, from project_snapshot or the add_*_channel result.
        #[schemars(with = "u32")]
        channel: ChannelId,
    },
    /// Mixer track volume.
    MixerVolume {
        /// Mixer track index: 0 is master, inserts are 1 to 32.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
    },
    /// Mixer track pan.
    MixerPan {
        /// Mixer track index: 0 is master, inserts are 1 to 32.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
    },
    /// A parameter of an instrument or effect.
    ProcessorParam {
        /// Instrument channel or effect slot.
        owner: ProcessorOwner,
        /// Parameter id from get_processor_params.
        param: u32,
    },
    /// Song tempo.
    Tempo,
}

/// Shape of the automation segment that starts at a point.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CurveSpec {
    /// One curve; tension bends it, zero tension is a straight line.
    #[default]
    Single,
    /// Keeps the start value until the next point.
    Hold,
    /// S-curve that eases in and out.
    Smooth,
    /// Equal steps; tension sets how many.
    Stairs,
}

/// How a note glides in pitch (FL's Slide and Porta flags).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum GlideSpec {
    /// A plain note.
    #[default]
    Off,
    /// Bends the notes already sounding on the channel to this key.
    Slide,
    /// Glides from the previous note's key.
    Portamento,
}

/// Transport play mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PlayModeSpec {
    /// Loop the selected pattern.
    Pattern,
    /// Play the playlist.
    Song,
}

/// A window area of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PanelSpec {
    /// Song arrangement.
    Playlist,
    /// Channel rack and step sequencer.
    ChannelRack,
    /// Note editor for the selected channel.
    PianoRoll,
    /// Mixer.
    Mixer,
    /// Sample browser.
    Browser,
}

/// Where the playlist opens patterns, as FL Studio's "Edit patterns in".
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PatternEditorSpec {
    /// The piano roll for patterns with piano roll notes, else the channel
    /// rack.
    #[default]
    Automatic,
    /// Always the channel rack.
    ChannelRack,
    /// Always the piano roll.
    PianoRoll,
}

/// What a playlist track is set up for, as FL Studio's Track Mode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TrackModeSpec {
    /// Any clip type.
    #[default]
    Normal,
    /// Audio recording and audio clips.
    Audio,
    /// An instrument played from the track.
    Instrument,
}

/// WAV sample format.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BitDepthSpec {
    /// 16-bit integer.
    #[default]
    Pcm16,
    /// 24-bit integer.
    Pcm24,
}

/// Whether a processor plays notes or processes audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ProcessorKindSpec {
    /// Plays notes on an instrument channel.
    Instrument,
    /// Processes audio in a mixer insert slot.
    Effect,
}
