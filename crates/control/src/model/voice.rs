//! Wire forms of channel voice rules: cut groups, mono, portamento and the
//! arpeggiator.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{ArpChord, ArpDirection, ArpSettings, ChannelVoice};

/// Order in which the arpeggiator walks the held keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArpDirectionSpec {
    /// Arpeggiator off; notes play as written.
    #[default]
    Off,
    /// Lowest to highest key, repeating.
    Up,
    /// Highest to lowest key, repeating.
    Down,
    /// Up then down; the top and bottom keys play once per turn.
    UpDown,
    /// Up then down; the top and bottom keys play twice in a row.
    Sticky,
    /// A held key at random.
    Random,
}

/// A chord the arpeggiator builds on each held key.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ArpChordSpec {
    /// Only the held keys.
    #[default]
    Off,
    /// Root, major third, fifth.
    Major,
    /// Root, minor third, fifth.
    Minor,
    /// Major triad and major seventh.
    Major7,
    /// Minor triad and minor seventh.
    Minor7,
    /// Root and fifth.
    Power,
}

/// Arpeggiator settings to change. Fields left out keep their value.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ArpSpec {
    /// Walk order; off disables the arpeggiator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub direction: Option<ArpDirectionSpec>,
    /// Octaves the arpeggio spans, 1 to 4.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<u8>,
    /// Step length in ticks, 3 to 384 (24 is one sixteenth step); follows
    /// the tempo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time_ticks: Option<u32>,
    /// Share of a step each note sounds, 0.05 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gate: Option<f32>,
    /// Times each key plays before the next, 1 to 16.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repeat: Option<u8>,
    /// Chord built on each held key.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chord: Option<ArpChordSpec>,
}

/// A channel's voice rules, as project_snapshot reports them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct VoiceView {
    /// Cut group this channel's notes silence; 0 is none.
    pub cut: u8,
    /// Cut group that silences this channel; 0 is none.
    pub cut_by: u8,
    /// Cut and cut_by share a group, so each note silences this channel's
    /// earlier notes (FL's Cut itself).
    pub cut_itself: bool,
    /// One note at a time.
    pub mono: bool,
    /// Notes glide in pitch from the previous one (sampler channels).
    pub porta: bool,
    /// Glide time in milliseconds.
    pub slide_ms: f32,
    /// Share of the global swing the channel follows, 0 to 1.
    pub swing_mix: f32,
    /// How late notes play, 0 to 1 step.
    #[serde(default)]
    pub time_shift: f32,
    /// Arpeggiator.
    pub arp: ArpView,
    /// Mixer track whose note-reading effects also get this channel's
    /// notes, or null.
    pub note_target: Option<u16>,
}

/// Arpeggiator settings as project_snapshot reports them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ArpView {
    /// Walk order; off means the arpeggiator is off.
    pub direction: ArpDirectionSpec,
    /// Octaves spanned.
    pub range: u8,
    /// Step length in ticks.
    pub time_ticks: u32,
    /// Share of a step each note sounds.
    pub gate: f32,
    /// Times each key repeats.
    pub repeat: u8,
    /// Chord built on each held key.
    pub chord: ArpChordSpec,
}

impl From<ArpDirectionSpec> for ArpDirection {
    fn from(spec: ArpDirectionSpec) -> Self {
        match spec {
            ArpDirectionSpec::Off => Self::Off,
            ArpDirectionSpec::Up => Self::Up,
            ArpDirectionSpec::Down => Self::Down,
            ArpDirectionSpec::UpDown => Self::UpDown,
            ArpDirectionSpec::Sticky => Self::Sticky,
            ArpDirectionSpec::Random => Self::Random,
        }
    }
}

impl From<ArpDirection> for ArpDirectionSpec {
    fn from(direction: ArpDirection) -> Self {
        match direction {
            ArpDirection::Off => Self::Off,
            ArpDirection::Up => Self::Up,
            ArpDirection::Down => Self::Down,
            ArpDirection::UpDown => Self::UpDown,
            ArpDirection::Sticky => Self::Sticky,
            ArpDirection::Random => Self::Random,
        }
    }
}

impl From<ArpChordSpec> for ArpChord {
    fn from(spec: ArpChordSpec) -> Self {
        match spec {
            ArpChordSpec::Off => Self::Off,
            ArpChordSpec::Major => Self::Major,
            ArpChordSpec::Minor => Self::Minor,
            ArpChordSpec::Major7 => Self::Major7,
            ArpChordSpec::Minor7 => Self::Minor7,
            ArpChordSpec::Power => Self::Power,
        }
    }
}

impl From<ArpChord> for ArpChordSpec {
    fn from(chord: ArpChord) -> Self {
        match chord {
            ArpChord::Off => Self::Off,
            ArpChord::Major => Self::Major,
            ArpChord::Minor => Self::Minor,
            ArpChord::Major7 => Self::Major7,
            ArpChord::Minor7 => Self::Minor7,
            ArpChord::Power => Self::Power,
        }
    }
}

impl From<ArpSettings> for ArpView {
    fn from(arp: ArpSettings) -> Self {
        Self {
            direction: arp.direction.into(),
            range: arp.range,
            time_ticks: arp.time_ticks,
            gate: arp.gate,
            repeat: arp.repeat,
            chord: arp.chord.into(),
        }
    }
}

impl From<ChannelVoice> for VoiceView {
    fn from(voice: ChannelVoice) -> Self {
        Self {
            cut: voice.cut,
            cut_by: voice.cut_by,
            cut_itself: voice.cuts_itself(),
            mono: voice.mono,
            porta: voice.porta,
            slide_ms: voice.slide_ms,
            swing_mix: voice.swing_mix,
            time_shift: voice.time_shift,
            arp: voice.arp.into(),
            note_target: voice.note_target.map(|track| track.0),
        }
    }
}
