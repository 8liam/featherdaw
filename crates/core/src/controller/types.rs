//! Internal controllers: values computed inside the project that drive
//! parameters through target links, like FL's peak, envelope, keyboard,
//! formula and X-Y controllers.

use serde::{Deserialize, Serialize};

use crate::automation::{AutomationPoint, AutomationTarget};
use crate::ids::{ChannelId, ControllerId, MixerTrackIndex};

/// An internal controller: one or two outputs, each 0.0 to 1.0, linked to
/// up to `MAX_PEAK_CONTROLLER_TARGETS` targets.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "ControllerRepr")]
pub struct Controller {
    /// Stable id.
    pub id: ControllerId,
    /// Display name.
    pub name: String,
    /// What computes the outputs.
    pub kind: ControllerKind,
    /// What the outputs drive, each target once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<TargetLink>,
}

/// The kinds of internal controller and their settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerKind {
    /// Follows the level of a mixer track, plus an LFO.
    Peak(PeakSettings),
    /// A drawn envelope that restarts on each note of a channel, plus an LFO.
    Envelope(EnvelopeSettings),
    /// The pitch and velocity of the last note of a channel.
    Keyboard(KeyboardSettings),
    /// An expression of three knobs, time and beat.
    Formula(FormulaSettings),
    /// A two-axis pad.
    Xy(XySettings),
}

/// Which kind a controller is, without its settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControllerKindTag {
    /// See `ControllerKind::Peak`.
    Peak,
    /// See `ControllerKind::Envelope`.
    Envelope,
    /// See `ControllerKind::Keyboard`.
    Keyboard,
    /// See `ControllerKind::Formula`.
    Formula,
    /// See `ControllerKind::Xy`.
    Xy,
}

/// FL's Fruity Peak Controller settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeakSettings {
    /// Mixer track whose post-fader level is followed.
    pub source: MixerTrackIndex,
    /// Knob position, 0.0 to 1.0, the targets sit at in silence.
    pub base: f32,
    /// How far a full-scale level moves the targets from `base`,
    /// `-1.0` to `1.0`. Negative values duck.
    pub volume: f32,
    /// Bend of the level curve, -1.0 to 1.0. 0.0 is linear; positive values
    /// respond later, negative values sooner.
    pub tension: f32,
    /// Rise time of the level follower in milliseconds.
    pub attack_ms: f32,
    /// Fall time of the level follower in milliseconds.
    pub release_ms: f32,
    /// LFO added to the output. Older files have none.
    #[serde(default, skip_serializing_if = "Lfo::is_off")]
    pub lfo: Lfo,
}

/// Envelope controller settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EnvelopeSettings {
    /// Channel whose notes restart the envelope.
    pub channel: ChannelId,
    /// The drawn envelope, times in ticks from the note start, sorted.
    pub points: Vec<AutomationPoint>,
    /// Point the envelope holds at while the note is held, if any. It
    /// runs on past it after the note ends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustain: Option<u16>,
    /// LFO added to the output.
    #[serde(default, skip_serializing_if = "Lfo::is_off")]
    pub lfo: Lfo,
}

/// Keyboard controller settings. Output 0 is pitch, output 1 velocity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeyboardSettings {
    /// Channel whose notes are followed.
    pub channel: ChannelId,
    /// Key at pitch output 0.0.
    pub key_low: u8,
    /// Key at pitch output 1.0, above `key_low`.
    pub key_high: u8,
}

/// Formula controller settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormulaSettings {
    /// The expression. See `parse_formula` for the grammar.
    pub expression: String,
    /// Input knob `a`, 0.0 to 1.0.
    pub a: f32,
    /// Input knob `b`, 0.0 to 1.0.
    pub b: f32,
    /// Input knob `c`, 0.0 to 1.0.
    pub c: f32,
}

/// X-Y controller settings. Output 0 is X, output 1 is Y.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct XySettings {
    /// Horizontal position, 0.0 to 1.0.
    pub x: f32,
    /// Vertical position, 0.0 to 1.0.
    pub y: f32,
}

/// Waveform of a controller LFO.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LfoShape {
    /// Sine.
    #[default]
    Sine,
    /// Triangle.
    Triangle,
    /// Rising saw.
    Saw,
    /// Square.
    Square,
}

/// A low-frequency oscillator added to a controller's output.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Lfo {
    /// Waveform.
    pub shape: LfoShape,
    /// Free-running speed in cycles per second, used when not synced.
    pub speed_hz: f32,
    /// Cycle length in beats when synced to the tempo. While the song
    /// plays the phase follows the playhead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_beats: Option<f32>,
    /// Depth, -1.0 to 1.0, as a share of the knob range. 0.0 is off.
    pub amount: f32,
}

/// One target an output drives, with the knob range it sweeps.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(from = "TargetLinkRepr")]
pub struct TargetLink {
    /// Output index: 0, or 1 for the second output of a keyboard or X-Y
    /// controller.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub output: u8,
    /// What it drives.
    pub target: AutomationTarget,
    /// Knob position at output 0.0, 0.0 to 1.0.
    pub min: f32,
    /// Knob position at output 1.0, 0.0 to 1.0. Below `min` inverts.
    pub max: f32,
    /// Bend of the output-to-knob curve, -1.0 to 1.0. 0.0 is linear.
    #[serde(default)]
    pub curve: f32,
}

fn is_zero(value: &u8) -> bool {
    *value == 0
}

/// A target link as saved now, or a bare target as peak controllers saved
/// before links had a range.
#[derive(Deserialize)]
#[serde(untagged)]
enum TargetLinkRepr {
    Link {
        #[serde(default)]
        output: u8,
        target: AutomationTarget,
        min: f32,
        max: f32,
        #[serde(default)]
        curve: f32,
    },
    Bare(AutomationTarget),
}

impl From<TargetLinkRepr> for TargetLink {
    fn from(repr: TargetLinkRepr) -> Self {
        match repr {
            TargetLinkRepr::Link {
                output,
                target,
                min,
                max,
                curve,
            } => Self {
                output,
                target,
                min,
                max,
                curve,
            },
            TargetLinkRepr::Bare(target) => Self::full(target),
        }
    }
}

/// A controller as saved now, or a peak controller as saved before
/// controllers had kinds.
#[derive(Deserialize)]
#[serde(untagged)]
enum ControllerRepr {
    Current {
        id: ControllerId,
        name: String,
        kind: ControllerKind,
        #[serde(default)]
        targets: Vec<TargetLink>,
    },
    Peak {
        id: ControllerId,
        name: String,
        source: MixerTrackIndex,
        base: f32,
        volume: f32,
        tension: f32,
        attack_ms: f32,
        release_ms: f32,
        #[serde(default)]
        targets: Vec<TargetLink>,
    },
}

impl From<ControllerRepr> for Controller {
    fn from(repr: ControllerRepr) -> Self {
        match repr {
            ControllerRepr::Current {
                id,
                name,
                kind,
                targets,
            } => Self {
                id,
                name,
                kind,
                targets,
            },
            ControllerRepr::Peak {
                id,
                name,
                source,
                base,
                volume,
                tension,
                attack_ms,
                release_ms,
                targets,
            } => Self {
                id,
                name,
                kind: ControllerKind::Peak(PeakSettings {
                    source,
                    base,
                    volume,
                    tension,
                    attack_ms,
                    release_ms,
                    lfo: Lfo::default(),
                }),
                targets,
            },
        }
    }
}
