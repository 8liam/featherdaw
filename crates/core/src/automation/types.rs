//! Automation model types.

use serde::{Deserialize, Serialize};
use studio_plugin::ParamId;

use crate::color::Rgb;
use crate::ids::{AutomationId, ChannelId, EffectSlotId, MixerTrackIndex, PatternId};
use crate::project::ProcessorKey;
use crate::time::Tick;

/// An envelope that drives one value, placed in the playlist through clips.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Automation {
    /// Stable id.
    pub id: AutomationId,
    /// Display name.
    pub name: String,
    /// Display color.
    pub color: Rgb,
    /// What the envelope drives.
    pub target: AutomationTarget,
    /// Sorted by time. Each point's shape applies to the segment after it.
    pub points: Vec<AutomationPoint>,
    /// The pattern it belongs to, as FL's event editor data: it plays
    /// wherever that pattern plays, times from the pattern start, and needs
    /// no clip. Older files have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pattern: Option<PatternId>,
}

/// One envelope point.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AutomationPoint {
    /// Position from the start of the envelope.
    pub time: Tick,
    /// Knob position, 0.0 to 1.0.
    pub value: f32,
    /// Shape of the segment that starts here.
    pub shape: CurveShape,
    /// Bend of that segment, -1.0 to 1.0. 0.0 is straight for `Single`.
    pub tension: f32,
}

/// How a segment moves from one point to the next.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum CurveShape {
    /// One curve. Tension bends it; zero tension is a straight line.
    #[default]
    Single,
    /// Keeps the start value until the next point.
    Hold,
    /// An S-curve that eases in and out.
    Smooth,
    /// Equal steps. Tension sets how many.
    Stairs,
    /// Two mirrored curves meeting half way, an S or its inverse. Tension
    /// bends both; zero tension is a straight line.
    DoubleCurve,
    /// A square wave between the start and end values, ending on the end
    /// value. Tension sets how many pulses, as stairs sets steps.
    Pulse,
}

/// What an automation clip drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AutomationTarget {
    /// A channel setting.
    Channel {
        /// The channel.
        channel: ChannelId,
        /// Which setting.
        param: ChannelAutomation,
    },
    /// A mixer track setting.
    MixerTrack {
        /// The track.
        track: MixerTrackIndex,
        /// Which setting.
        param: MixerAutomation,
    },
    /// The level of a post-fader send from one mixer track to another. Named
    /// apart from `LinkAction::MixerSend`, which saves in the same untagged
    /// `LinkTarget`, so old send links still load as actions.
    SendLevel {
        /// The sending track.
        track: MixerTrackIndex,
        /// The receiving track.
        to: MixerTrackIndex,
    },
    /// A setting of a mixer effect slot.
    EffectSlot {
        /// The slot.
        slot: EffectSlotId,
        /// Which setting.
        param: SlotAutomation,
    },
    /// A parameter of an instrument or effect.
    Processor {
        /// Instrument channel or effect slot.
        owner: ProcessorKey,
        /// Which parameter.
        param: ParamId,
    },
    /// The song tempo.
    Tempo,
}

/// An automatable channel setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelAutomation {
    /// Linear gain.
    Volume,
    /// Stereo position.
    Pan,
    /// Pitch offset in semitones.
    Pitch,
}

/// An automatable mixer track setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MixerAutomation {
    /// Linear gain.
    Volume,
    /// Stereo position.
    Pan,
}

/// An automatable effect slot setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SlotAutomation {
    /// Wet share, 0.0 (dry) to 1.0 (wet).
    Mix,
    /// Whether the effect runs: on from half way up.
    Enabled,
}
