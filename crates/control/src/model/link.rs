//! Wire forms of controller link settings.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{
    AutomationTarget, EncoderMode, LinkAction, LinkCurve, LinkSource, LinkTarget, MixerTrackIndex,
    TransportControl,
};

use super::AutomationTargetSpec;

// What a controller link moves: any automation target, a mixer send
// level, or a transport button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum LinkTargetSpec {
    // An automation target.
    Value(AutomationTargetSpec),
    // A send level or transport button.
    Action(LinkActionSpec),
}

// A link target that automation cannot reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "target", rename_all = "snake_case")]
pub enum LinkActionSpec {
    // Level of the send from `track` into `to`, 0 to 2. Moving it up adds
    // the send.
    MixerSend {
        // Sending mixer track: 0 is master, inserts are 1 to 32.
        #[schemars(with = "u16")]
        track: MixerTrackIndex,
        // Receiving mixer track.
        #[schemars(with = "u16")]
        to: MixerTrackIndex,
    },
    // Play, or pause while playing; pressed when the control turns on.
    TransportPlay,
    // Stop.
    TransportStop,
    // Arm or disarm recording.
    TransportRecord,
}

// Kind of MIDI message a link listens to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkSourceSpec {
    // Control change `cc`.
    #[default]
    Cc,
    // Note `cc` (the key): velocity while held, zero on release.
    Note,
    // The pitch wheel; `cc` must be 0.
    PitchBend,
}

// Mapping formula from control value to knob position.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LinkCurveSpec {
    // One to one.
    #[default]
    Linear,
    // Up on the control is down on the knob.
    Inverted,
    // Fine in the low range.
    Log,
    // Fine in the high range.
    InvertedLog,
}

// How the control sends its value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum EncoderModeSpec {
    // Value is position (faders and knobs with end stops).
    #[default]
    Absolute,
    // Endless encoder: 1 to 63 up, 127 down to 65 down.
    TwosComplement,
    // Endless encoder: bit 6 means down, low bits count ticks.
    SignMagnitude,
    // Endless encoder: 64 is still, above up, below down.
    BinaryOffset,
}

impl From<LinkTargetSpec> for LinkTarget {
    fn from(spec: LinkTargetSpec) -> Self {
        match spec {
            LinkTargetSpec::Value(target) => Self::Value(AutomationTarget::from(target)),
            LinkTargetSpec::Action(action) => Self::Action(match action {
                LinkActionSpec::MixerSend { track, to } => LinkAction::MixerSend { track, to },
                LinkActionSpec::TransportPlay => LinkAction::Transport(TransportControl::Play),
                LinkActionSpec::TransportStop => LinkAction::Transport(TransportControl::Stop),
                LinkActionSpec::TransportRecord => LinkAction::Transport(TransportControl::Record),
            }),
        }
    }
}

impl From<LinkTarget> for LinkTargetSpec {
    fn from(target: LinkTarget) -> Self {
        match target {
            LinkTarget::Value(target) => Self::Value(target.into()),
            LinkTarget::Action(action) => Self::Action(match action {
                LinkAction::MixerSend { track, to } => LinkActionSpec::MixerSend { track, to },
                LinkAction::Transport(TransportControl::Play) => LinkActionSpec::TransportPlay,
                LinkAction::Transport(TransportControl::Stop) => LinkActionSpec::TransportStop,
                LinkAction::Transport(TransportControl::Record) => LinkActionSpec::TransportRecord,
            }),
        }
    }
}

impl From<AutomationTargetSpec> for LinkTargetSpec {
    fn from(spec: AutomationTargetSpec) -> Self {
        Self::Value(spec)
    }
}

macro_rules! mirror {
    ($spec:ident <-> $core:ident { $($variant:ident),* $(,)? }) => {
        impl From<$spec> for $core {
            fn from(spec: $spec) -> Self {
                match spec {
                    $($spec::$variant => Self::$variant,)*
                }
            }
        }
        impl From<$core> for $spec {
            fn from(value: $core) -> Self {
                match value {
                    $($core::$variant => Self::$variant,)*
                }
            }
        }
    };
}

mirror!(LinkSourceSpec <-> LinkSource { Cc, Note, PitchBend });
mirror!(LinkCurveSpec <-> LinkCurve { Linear, Inverted, Log, InvertedLog });
mirror!(EncoderModeSpec <-> EncoderMode {
    Absolute,
    TwosComplement,
    SignMagnitude,
    BinaryOffset,
});
