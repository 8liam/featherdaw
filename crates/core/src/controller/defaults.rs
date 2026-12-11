//! Constructors and small queries of internal controllers.

use crate::automation::{AutomationPoint, AutomationTarget, CurveShape};
use crate::config::{
    DEFAULT_CONTROLLER_KNOB, DEFAULT_FORMULA, DEFAULT_LFO_SPEED_HZ, DEFAULT_PEAK_ATTACK_MS,
    DEFAULT_PEAK_BASE, DEFAULT_PEAK_RELEASE_MS, DEFAULT_PEAK_VOLUME, ENVELOPE_CONTROLLER_NAME,
    FORMULA_CONTROLLER_NAME, KEYBOARD_CONTROLLER_NAME, MIDI_KEY_MAX, PEAK_CONTROLLER_NAME, PPQ,
    XY_CONTROLLER_NAME,
};
use crate::ids::{ChannelId, ControllerId, MixerTrackIndex};
use crate::time::Tick;

use super::types::*;

impl Controller {
    /// A controller that drives nothing yet.
    pub fn new(id: ControllerId, name: impl Into<String>, kind: ControllerKind) -> Self {
        Self {
            id,
            name: name.into(),
            kind,
            targets: Vec::new(),
        }
    }

    /// A peak controller with default settings that follows `source`.
    pub fn peak(id: ControllerId, name: impl Into<String>, source: MixerTrackIndex) -> Self {
        Self::new(id, name, ControllerKind::Peak(PeakSettings::new(source)))
    }

    /// Peak settings, if this is a peak controller.
    pub fn as_peak(&self) -> Option<&PeakSettings> {
        match &self.kind {
            ControllerKind::Peak(peak) => Some(peak),
            _ => None,
        }
    }

    /// Mutable peak settings, if this is a peak controller.
    pub fn as_peak_mut(&mut self) -> Option<&mut PeakSettings> {
        match &mut self.kind {
            ControllerKind::Peak(peak) => Some(peak),
            _ => None,
        }
    }
}

impl ControllerKind {
    /// Which kind this is.
    pub fn tag(&self) -> ControllerKindTag {
        match self {
            Self::Peak(_) => ControllerKindTag::Peak,
            Self::Envelope(_) => ControllerKindTag::Envelope,
            Self::Keyboard(_) => ControllerKindTag::Keyboard,
            Self::Formula(_) => ControllerKindTag::Formula,
            Self::Xy(_) => ControllerKindTag::Xy,
        }
    }

    /// The LFO, for the kinds that have one.
    pub fn lfo(&self) -> Option<&Lfo> {
        match self {
            Self::Peak(peak) => Some(&peak.lfo),
            Self::Envelope(envelope) => Some(&envelope.lfo),
            Self::Keyboard(_) | Self::Formula(_) | Self::Xy(_) => None,
        }
    }

    /// The mutable LFO, for the kinds that have one.
    pub fn lfo_mut(&mut self) -> Option<&mut Lfo> {
        match self {
            Self::Peak(peak) => Some(&mut peak.lfo),
            Self::Envelope(envelope) => Some(&mut envelope.lfo),
            Self::Keyboard(_) | Self::Formula(_) | Self::Xy(_) => None,
        }
    }
}

impl ControllerKindTag {
    /// How many outputs a controller of this kind has.
    pub fn outputs(self) -> u8 {
        match self {
            Self::Keyboard | Self::Xy => 2,
            Self::Peak | Self::Envelope | Self::Formula => 1,
        }
    }

    /// Name prefix of new controllers of this kind.
    pub fn default_name(self) -> &'static str {
        match self {
            Self::Peak => PEAK_CONTROLLER_NAME,
            Self::Envelope => ENVELOPE_CONTROLLER_NAME,
            Self::Keyboard => KEYBOARD_CONTROLLER_NAME,
            Self::Formula => FORMULA_CONTROLLER_NAME,
            Self::Xy => XY_CONTROLLER_NAME,
        }
    }
}

impl PeakSettings {
    /// Default settings following `source`, LFO off.
    pub fn new(source: MixerTrackIndex) -> Self {
        Self {
            source,
            base: DEFAULT_PEAK_BASE,
            volume: DEFAULT_PEAK_VOLUME,
            tension: 0.0,
            attack_ms: DEFAULT_PEAK_ATTACK_MS,
            release_ms: DEFAULT_PEAK_RELEASE_MS,
            lfo: Lfo::default(),
        }
    }

    /// Knob position, 0.0 to 1.0, for a follower level, 0.0 to 1.0,
    /// without the LFO.
    pub fn output(&self, level: f32) -> f32 {
        crate::automation::peak_output(self.base, self.volume, self.tension, level)
    }
}

impl EnvelopeSettings {
    /// A short attack, decay, sustain and release shape on `channel`.
    pub fn new(channel: ChannelId) -> Self {
        let point = |time: u32, value: f32| AutomationPoint {
            time: Tick(u64::from(time)),
            value,
            shape: CurveShape::Single,
            tension: 0.0,
        };
        Self {
            channel,
            points: vec![
                point(0, 0.0),
                point(PPQ / 8, 1.0),
                point(PPQ / 2, 0.6),
                point(PPQ, 0.0),
            ],
            sustain: Some(2),
            lfo: Lfo::default(),
        }
    }
}

impl KeyboardSettings {
    /// The full key range of `channel`.
    pub fn new(channel: ChannelId) -> Self {
        Self {
            channel,
            key_low: 0,
            key_high: MIDI_KEY_MAX,
        }
    }
}

impl Default for FormulaSettings {
    fn default() -> Self {
        Self {
            expression: DEFAULT_FORMULA.to_owned(),
            a: DEFAULT_CONTROLLER_KNOB,
            b: DEFAULT_CONTROLLER_KNOB,
            c: DEFAULT_CONTROLLER_KNOB,
        }
    }
}

impl Default for XySettings {
    fn default() -> Self {
        Self {
            x: DEFAULT_CONTROLLER_KNOB,
            y: DEFAULT_CONTROLLER_KNOB,
        }
    }
}

impl Default for Lfo {
    fn default() -> Self {
        Self {
            shape: LfoShape::Sine,
            speed_hz: DEFAULT_LFO_SPEED_HZ,
            sync_beats: None,
            amount: 0.0,
        }
    }
}

impl Lfo {
    /// Whether it adds nothing and keeps its defaults, so files leave it out.
    pub fn is_off(&self) -> bool {
        *self == Self::default()
    }
}

impl TargetLink {
    /// A link from output 0 over the full knob range, as peak controller
    /// links were before they had a range.
    pub fn full(target: AutomationTarget) -> Self {
        Self {
            output: 0,
            target,
            min: 0.0,
            max: 1.0,
            curve: 0.0,
        }
    }
}
