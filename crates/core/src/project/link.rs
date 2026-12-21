//! Hardware controller links, FL Studio's "Link to controller" and its
//! Remote control settings, and the pure math that turns a MIDI message
//! into a knob position.

use serde::{Deserialize, Serialize};

use crate::automation::AutomationTarget;
use crate::config::{
    LINK_LOG_BASE, LINK_PICKUP_TOLERANCE, LINK_RELATIVE_STEP, MIDI_CHANNEL_MASK, MIDI_CHANNELS,
    MIDI_DATA_MAX, MIDI_STATUS_CC, MIDI_STATUS_NOTE_OFF, MIDI_STATUS_NOTE_ON,
    MIDI_STATUS_PITCH_BEND, PITCH_BEND_MAX,
};
use crate::ids::MixerTrackIndex;

/// A MIDI control linked to a project value or a transport button, as FL
/// Studio's "Link to controller". Links whose target is gone stay saved and
/// do nothing. Every field after `target` came later: older files have
/// none, which reads as a plain CC moving the whole range.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ControllerLink {
    /// MIDI channel, 0 to 15, or `None` for any channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub midi_channel: Option<u8>,
    /// Controller number, or the key of a note source, 0 to 127. Pitch bend
    /// links keep 0.
    pub cc: u8,
    /// What the control moves.
    pub target: LinkTarget,
    /// Kind of MIDI message the link listens to.
    #[serde(default, skip_serializing_if = "is_default")]
    pub source: LinkSource,
    /// Knob position, 0 to 1, at the control's lowest value.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub min: f32,
    /// Knob position, 0 to 1, at the control's highest value.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub max: f32,
    /// Mapping formula from control value to knob position.
    #[serde(default, skip_serializing_if = "is_default")]
    pub curve: LinkCurve,
    /// Soft takeover: the control moves the value only once it reaches it.
    #[serde(default, skip_serializing_if = "is_false")]
    pub pickup: bool,
    /// How the control sends its value: absolute, or one of the relative
    /// codes of endless encoders.
    #[serde(default, skip_serializing_if = "is_default")]
    pub encoder: EncoderMode,
    /// MIDI feedback: when the value moves, send its position back to the
    /// controller so motorised faders and LED rings follow.
    #[serde(default, skip_serializing_if = "is_false")]
    pub feedback: bool,
}

fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

fn is_zero(value: &f32) -> bool {
    *value == 0.0
}

fn is_one(value: &f32) -> bool {
    *value == 1.0
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn one() -> f32 {
    1.0
}

/// What a controller link moves.
///
/// A value target saves exactly as an [`AutomationTarget`] did, so files
/// from before mixer send and transport links still load.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum LinkTarget {
    /// An automatable value.
    Value(AutomationTarget),
    /// A mixer send level or a transport button.
    Action(LinkAction),
}

impl From<AutomationTarget> for LinkTarget {
    fn from(target: AutomationTarget) -> Self {
        Self::Value(target)
    }
}

impl LinkTarget {
    /// The automation target, when this is one.
    pub fn value(self) -> Option<AutomationTarget> {
        match self {
            Self::Value(target) => Some(target),
            Self::Action(_) => None,
        }
    }

    /// The transport button, when this is one.
    pub fn transport(self) -> Option<TransportControl> {
        match self {
            Self::Action(LinkAction::Transport(control)) => Some(control),
            _ => None,
        }
    }
}

/// A link target that automation clips cannot reach.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkAction {
    /// Level of the send from `track` into `to`. Moving it up from zero
    /// adds the send.
    MixerSend {
        /// Sending track.
        track: MixerTrackIndex,
        /// Receiving track.
        to: MixerTrackIndex,
    },
    /// A transport button, pressed when the control goes from off to on.
    Transport(TransportControl),
}

/// A transport button a controller can press.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransportControl {
    /// Play, or pause while playing.
    Play,
    /// Stop and return to the start.
    Stop,
    /// Arm or disarm recording.
    Record,
}

/// Kind of MIDI message a link listens to.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LinkSource {
    /// Control change number `cc`.
    #[default]
    Cc,
    /// Key `cc`: velocity while held, zero on release (FL's Hold mode).
    Note,
    /// The pitch wheel, 14 bits.
    PitchBend,
}

/// Mapping formula from control value to knob position, as FL's Remote
/// control settings menu.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum LinkCurve {
    /// One to one.
    #[default]
    Linear,
    /// Higher control values give lower knob positions.
    Inverted,
    /// Fine in the low range, coarse in the high range.
    Log,
    /// Coarse in the low range, fine in the high range.
    InvertedLog,
}

/// How a control sends its value. The relative codes are those of endless
/// encoders; each tick moves the knob `LINK_RELATIVE_STEP` of the range.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum EncoderMode {
    /// The value is the position.
    #[default]
    Absolute,
    /// 1 to 63 up, 127 down to 64 down (127 is one tick down).
    TwosComplement,
    /// Bit 6 set means down; the low six bits count ticks.
    SignMagnitude,
    /// 64 is still: above goes up, below goes down.
    BinaryOffset,
}

/// One incoming MIDI message, as links see it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlInput {
    /// MIDI channel, 0 to 15.
    pub channel: u8,
    /// Message kind.
    pub source: LinkSource,
    /// Controller number or key; 0 for pitch bend.
    pub number: u8,
    /// 0 to 127, or 0 to 16383 for pitch bend. A note off is 0.
    pub value: u16,
}

impl ControlInput {
    /// The value as 0.0 to 1.0.
    pub fn unit(&self) -> f64 {
        let top = match self.source {
            LinkSource::PitchBend => PITCH_BEND_MAX,
            LinkSource::Cc | LinkSource::Note => u16::from(MIDI_DATA_MAX),
        };
        f64::from(self.value.min(top)) / f64::from(top)
    }

    /// Whether the control is on: at least half way.
    pub fn is_on(&self) -> bool {
        self.unit() >= 0.5
    }
}

impl Default for ControllerLink {
    fn default() -> Self {
        Self {
            midi_channel: None,
            cc: 0,
            target: LinkTarget::Value(AutomationTarget::Tempo),
            source: LinkSource::Cc,
            min: 0.0,
            max: 1.0,
            curve: LinkCurve::Linear,
            pickup: false,
            encoder: EncoderMode::Absolute,
            feedback: false,
        }
    }
}

impl ControllerLink {
    /// A whole-range link from CC `cc` on any channel to `target`.
    pub fn cc(cc: u8, target: impl Into<LinkTarget>) -> Self {
        Self {
            cc,
            target: target.into(),
            ..Self::default()
        }
    }

    /// Whether a control change on `channel` with number `cc` drives this link.
    pub fn matches(&self, channel: u8, cc: u8) -> bool {
        self.source == LinkSource::Cc && self.cc == cc && self.listens_on(channel)
    }

    /// Whether `input` drives this link.
    pub fn hears(&self, input: &ControlInput) -> bool {
        self.source == input.source
            && (self.source == LinkSource::PitchBend || self.cc == input.number)
            && self.listens_on(input.channel)
    }

    fn listens_on(&self, channel: u8) -> bool {
        self.midi_channel.is_none_or(|own| own == channel)
    }

    /// Whether both links listen to the same control.
    pub fn same_control(&self, other: &Self) -> bool {
        self.source == other.source
            && self.cc == other.cc
            && self.midi_channel == other.midi_channel
    }

    /// Whether the numbers are in range: channel, controller, knob range,
    /// relative modes only on control changes, and feedback only for
    /// values.
    pub fn is_valid(&self) -> bool {
        let unit = |value: f32| value.is_finite() && (0.0..=1.0).contains(&value);
        self.cc <= MIDI_DATA_MAX
            && self
                .midi_channel
                .is_none_or(|channel| channel < MIDI_CHANNELS)
            && unit(self.min)
            && unit(self.max)
            && (self.source != LinkSource::PitchBend || self.cc == 0)
            && (self.encoder == EncoderMode::Absolute || self.source == LinkSource::Cc)
            && !(self.feedback && self.target.transport().is_some())
    }

    /// The knob position, 0 to 1, an absolute value gives.
    pub fn absolute_position(&self, input: &ControlInput) -> f64 {
        let shaped = shape(self.curve, input.unit());
        let min = f64::from(self.min);
        (min + (f64::from(self.max) - min) * shaped).clamp(0.0, 1.0)
    }

    /// The control value, 0 to 127 or 0 to 16383 for pitch bend, that puts
    /// the knob at `position`: the inverse of [`Self::absolute_position`].
    /// Positions outside the link's range give its nearest end. `None` when
    /// min and max are equal, so every value gives the same position.
    pub fn feedback_value(&self, position: f64) -> Option<u16> {
        let (min, max) = (f64::from(self.min), f64::from(self.max));
        let span = max - min;
        if span.abs() < f64::EPSILON || !position.is_finite() {
            return None;
        }
        let unit = unshape(self.curve, ((position - min) / span).clamp(0.0, 1.0));
        let top = match self.source {
            LinkSource::PitchBend => PITCH_BEND_MAX,
            LinkSource::Cc | LinkSource::Note => u16::from(MIDI_DATA_MAX),
        };
        Some((unit * f64::from(top)).round().clamp(0.0, f64::from(top)) as u16)
    }

    /// The MIDI message that sends control value `value` on `channel` (the
    /// link's own channel wins): a control change, a note on (a note off
    /// for zero) or a pitch bend.
    pub fn feedback_message(&self, value: u16, channel: u8) -> [u8; 3] {
        let channel = self.midi_channel.unwrap_or(channel) & MIDI_CHANNEL_MASK;
        let data = u8::try_from(value.min(u16::from(MIDI_DATA_MAX))).unwrap_or(MIDI_DATA_MAX);
        match self.source {
            LinkSource::Cc => [MIDI_STATUS_CC | channel, self.cc, data],
            LinkSource::Note if value == 0 => [MIDI_STATUS_NOTE_OFF | channel, self.cc, 0],
            LinkSource::Note => [MIDI_STATUS_NOTE_ON | channel, self.cc, data],
            LinkSource::PitchBend => {
                let value = value.min(PITCH_BEND_MAX);
                let low = u8::try_from(value & u16::from(MIDI_DATA_MAX)).unwrap_or(0);
                let high = u8::try_from(value >> 7).unwrap_or(MIDI_DATA_MAX);
                [MIDI_STATUS_PITCH_BEND | channel, low, high]
            }
        }
    }
}

/// `x`, 0 to 1, through a mapping formula.
pub fn shape(curve: LinkCurve, x: f64) -> f64 {
    let x = x.clamp(0.0, 1.0);
    let log = |x: f64| (LINK_LOG_BASE.powf(x) - 1.0) / (LINK_LOG_BASE - 1.0);
    match curve {
        LinkCurve::Linear => x,
        LinkCurve::Inverted => 1.0 - x,
        LinkCurve::Log => log(x),
        LinkCurve::InvertedLog => 1.0 - log(1.0 - x),
    }
}

/// The inverse of [`shape`]: the `x` that gives `y`.
pub fn unshape(curve: LinkCurve, y: f64) -> f64 {
    let y = y.clamp(0.0, 1.0);
    let unlog = |y: f64| (y * (LINK_LOG_BASE - 1.0) + 1.0).ln() / LINK_LOG_BASE.ln();
    match curve {
        LinkCurve::Linear => y,
        LinkCurve::Inverted => 1.0 - y,
        LinkCurve::Log => unlog(y),
        LinkCurve::InvertedLog => 1.0 - unlog(1.0 - y),
    }
    .clamp(0.0, 1.0)
}

/// Encoder ticks a relative value means: positive is up. `Absolute` gives 0.
pub fn relative_ticks(mode: EncoderMode, value: u8) -> i32 {
    let value = i32::from(value.min(MIDI_DATA_MAX));
    match mode {
        EncoderMode::Absolute => 0,
        EncoderMode::TwosComplement if value >= 64 => value - 128,
        EncoderMode::TwosComplement => value,
        EncoderMode::SignMagnitude if value & 0x40 != 0 => -(value & 0x3f),
        EncoderMode::SignMagnitude => value & 0x3f,
        EncoderMode::BinaryOffset => value - 64,
    }
}

/// What a link remembers between messages: soft takeover and button edges.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LinkMotion {
    /// The control has caught the value and moves it.
    engaged: bool,
    /// Knob position the control asked for last.
    last: Option<f64>,
    /// Knob position the link last set.
    sent: Option<f64>,
    /// The control was on at the last message.
    was_on: bool,
}

impl LinkMotion {
    /// Where `input` moves the knob of `link`, now at `current` (0 to 1).
    /// `None` when the link waits for soft takeover or the message does
    /// not move it.
    pub fn next_position(
        &mut self,
        link: &ControllerLink,
        input: &ControlInput,
        current: f64,
    ) -> Option<f64> {
        let current = current.clamp(0.0, 1.0);
        if link.encoder != EncoderMode::Absolute {
            let ticks = relative_ticks(
                link.encoder,
                u8::try_from(input.value).unwrap_or(MIDI_DATA_MAX),
            );
            if ticks == 0 {
                return None;
            }
            let span = f64::from(link.max) - f64::from(link.min);
            let (low, high) = (link.min.min(link.max), link.min.max(link.max));
            let next = (current + f64::from(ticks) * LINK_RELATIVE_STEP * span)
                .clamp(f64::from(low), f64::from(high));
            self.sent = Some(next);
            return Some(next);
        }
        let wanted = link.absolute_position(input);
        let previous = self.last.replace(wanted);
        if !link.pickup {
            self.sent = Some(wanted);
            return Some(wanted);
        }
        // Something else moved the value since the link last set it.
        if self
            .sent
            .is_some_and(|sent| (sent - current).abs() > LINK_PICKUP_TOLERANCE)
        {
            self.engaged = false;
        }
        let near = (wanted - current).abs() <= LINK_PICKUP_TOLERANCE;
        let crossed = previous
            .is_some_and(|previous| (previous - current).signum() != (wanted - current).signum());
        if self.engaged || near || crossed {
            self.engaged = true;
            self.sent = Some(wanted);
            Some(wanted)
        } else {
            None
        }
    }

    /// Whether `input` presses a button: off to on.
    pub fn pressed(&mut self, input: &ControlInput) -> bool {
        let on = match input.source {
            LinkSource::Note => input.value > 0,
            LinkSource::Cc | LinkSource::PitchBend => input.is_on(),
        };
        let pressed = on && !self.was_on;
        self.was_on = on;
        pressed
    }
}

/// Where "Link to controller" stands.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum LearnState {
    /// No link being made.
    #[default]
    Idle,
    /// The dialog is open for `draft`. With `auto_detect` the next MIDI
    /// message fills the draft's channel, source and number.
    Listening {
        /// The link as set so far.
        draft: ControllerLink,
        /// Moving a control fills the source.
        auto_detect: bool,
        /// A control was detected or typed in.
        detected: bool,
        /// The saved link the dialog changes; accepting replaces it.
        editing: Option<EditedLink>,
    },
}

/// A saved link opened in "Link to controller" to change.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EditedLink {
    /// The link as saved.
    pub link: ControllerLink,
    /// It is a global link, saved in the settings.
    pub global: bool,
}

/// A link "Link to controller" made, and the saved link it replaces.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LearnedLink {
    /// The link to save.
    pub link: ControllerLink,
    /// The saved link the dialog was opened to change, to remove.
    pub replaces: Option<EditedLink>,
}

/// Why a learned link was not made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LearnError {
    /// Nothing is being linked.
    #[error("no link is being made")]
    NotListening,
    /// No control was moved or chosen yet.
    #[error("move a control on your MIDI controller first")]
    NothingDetected,
    /// The settings are out of range.
    #[error("the link settings are out of range")]
    Invalid,
}

impl LearnState {
    /// Opens the dialog for `target` with default settings and auto detect.
    pub fn arm(&mut self, target: LinkTarget) {
        *self = Self::Listening {
            draft: ControllerLink {
                target,
                ..ControllerLink::default()
            },
            auto_detect: true,
            detected: false,
            editing: None,
        };
    }

    /// Opens the dialog to change `link`, auto detect off. `global` says
    /// where it is saved. Accepting replaces it, even when the control or
    /// target changed.
    pub fn edit(&mut self, link: ControllerLink, global: bool) {
        *self = Self::Listening {
            draft: link,
            auto_detect: false,
            detected: true,
            editing: Some(EditedLink { link, global }),
        };
    }

    /// Closes the dialog without linking.
    pub fn cancel(&mut self) {
        *self = Self::Idle;
    }

    /// The link being made, if any.
    pub fn draft(&self) -> Option<&ControllerLink> {
        match self {
            Self::Idle => None,
            Self::Listening { draft, .. } => Some(draft),
        }
    }

    /// Changes the draft's settings.
    pub fn update(&mut self, change: impl FnOnce(&mut ControllerLink)) {
        if let Self::Listening { draft, .. } = self {
            change(draft);
        }
    }

    /// Turns auto detect on or off.
    pub fn set_auto_detect(&mut self, on: bool) {
        if let Self::Listening { auto_detect, .. } = self {
            *auto_detect = on;
        }
    }

    /// Marks the typed-in source as chosen.
    pub fn choose(&mut self) {
        if let Self::Listening { detected, .. } = self {
            *detected = true;
        }
    }

    /// Feeds an incoming MIDI message. Returns true when it filled the
    /// draft: auto detect is on and it is not a note off. A detected
    /// pitch bend keeps number 0; relative modes reset on a non-CC source.
    pub fn feed(&mut self, input: &ControlInput) -> bool {
        let Self::Listening {
            draft,
            auto_detect: true,
            detected,
            ..
        } = self
        else {
            return false;
        };
        if input.source == LinkSource::Note && input.value == 0 {
            return false;
        }
        draft.midi_channel = Some(input.channel);
        draft.source = input.source;
        draft.cc = match input.source {
            LinkSource::PitchBend => 0,
            LinkSource::Cc | LinkSource::Note => input.number,
        };
        if input.source != LinkSource::Cc {
            draft.encoder = EncoderMode::Absolute;
        }
        *detected = true;
        true
    }

    /// Closes the dialog and returns the link to save, with the link it
    /// replaces when the dialog was opened to change one.
    pub fn accept(&mut self) -> Result<LearnedLink, LearnError> {
        let Self::Listening {
            draft,
            detected,
            editing,
            ..
        } = *self
        else {
            return Err(LearnError::NotListening);
        };
        if !detected {
            return Err(LearnError::NothingDetected);
        }
        if !draft.is_valid() {
            return Err(LearnError::Invalid);
        }
        *self = Self::Idle;
        Ok(LearnedLink {
            link: draft,
            replaces: editing,
        })
    }
}

/// `links` with `link` added, replacing a link on the same control.
pub fn with_link(links: &[ControllerLink], link: ControllerLink) -> Vec<ControllerLink> {
    replace_link(links, None, link)
}

/// `links` with `old` swapped for `link`, which takes its place in the
/// list. A link on the same control as `link` goes too. Without `old`, or
/// when `old` is not in `links`, `link` goes at the end.
pub fn replace_link(
    links: &[ControllerLink],
    old: Option<&ControllerLink>,
    link: ControllerLink,
) -> Vec<ControllerLink> {
    let index = old.and_then(|old| links.iter().position(|other| other == old));
    let mut kept: Vec<_> = links
        .iter()
        .enumerate()
        .filter(|(at, other)| Some(*at) != index && !other.same_control(&link))
        .map(|(_, other)| *other)
        .collect();
    let at = index.map_or(kept.len(), |index| {
        links[..index]
            .iter()
            .filter(|other| !other.same_control(&link))
            .count()
    });
    kept.insert(at, link);
    kept
}

/// `links` without `old`.
pub fn without_link(links: &[ControllerLink], old: &ControllerLink) -> Vec<ControllerLink> {
    links
        .iter()
        .filter(|other| *other != old)
        .copied()
        .collect()
}

/// The links `input` drives: project links first; a global link only when
/// no project link listens to the same control (FL's override rule).
pub fn active_links<'a>(
    project: &'a [ControllerLink],
    global: &'a [ControllerLink],
    input: &'a ControlInput,
) -> impl Iterator<Item = &'a ControllerLink> + 'a {
    let own = project.iter().filter(move |link| link.hears(input));
    let shadowed = project.iter().any(|link| link.hears(input));
    let global = global
        .iter()
        .filter(move |link| !shadowed && link.hears(input));
    own.chain(global)
}

#[cfg(test)]
mod tests;
