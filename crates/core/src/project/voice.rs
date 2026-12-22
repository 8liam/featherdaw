//! Channel voice rules from FL's channel settings Misc and Arp tabs: cut
//! groups, mono, portamento, the arpeggiator and where the notes go out.

use serde::{Deserialize, Serialize};

use crate::config::{
    ARP_GATE_MAX, ARP_GATE_MIN, ARP_RANGE_MAX, ARP_REPEAT_MAX, ARP_TIME_MAX_TICKS,
    ARP_TIME_MIN_TICKS, CUT_GROUP_MAX, DEFAULT_ARP_GATE, DEFAULT_ARP_TIME_TICKS, DEFAULT_SLIDE_MS,
    DEFAULT_SWING_MIX, SLIDE_MS_MAX,
};
use crate::ids::{ChannelId, MixerTrackIndex};

use super::types::Project;

/// How a channel's notes start and stop voices. The default changes
/// nothing, so files of channels that never touch it leave it out.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChannelVoice {
    /// Cut group this channel's notes silence, 0 for none. A note here
    /// releases every channel whose `cut_by` is the same group.
    pub cut: u8,
    /// Cut group that silences this channel, 0 for none.
    pub cut_by: u8,
    /// One note at a time: a new note releases the ones still sounding.
    pub mono: bool,
    /// Each new note glides in pitch from the previous one.
    pub porta: bool,
    /// Glide time in milliseconds, 0.0 to `SLIDE_MS_MAX`.
    pub slide_ms: f32,
    /// The arpeggiator.
    pub arp: ArpSettings,
    /// Share of the global swing this channel's notes follow, 0.0 to 1.0
    /// (FL's channel Swing mix).
    pub swing_mix: f32,
    /// How late scheduled notes play, 0.0 to 1.0 of a step (FL's channel
    /// Time Shift).
    pub time_shift: f32,
    /// Mixer track whose note-reading effects (such as the pitch corrector
    /// in MIDI mode) also get this channel's notes, like FL's channel MIDI
    /// out into Pitcher. The channel's own instrument still plays them.
    /// Instrument channels only.
    pub note_target: Option<MixerTrackIndex>,
}

impl Default for ChannelVoice {
    fn default() -> Self {
        Self {
            cut: 0,
            cut_by: 0,
            mono: false,
            porta: false,
            slide_ms: DEFAULT_SLIDE_MS,
            arp: ArpSettings::default(),
            swing_mix: DEFAULT_SWING_MIX,
            time_shift: 0.0,
            note_target: None,
        }
    }
}

impl ChannelVoice {
    /// Whether every field holds its default.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Whether a note here silences this channel's earlier notes: FL's Cut
    /// itself, the same group as cut and cut by.
    pub fn cuts_itself(&self) -> bool {
        self.cut > 0 && self.cut == self.cut_by
    }

    /// The same rules with every value moved into range.
    pub fn clamped(self) -> Self {
        Self {
            cut: self.cut.min(CUT_GROUP_MAX),
            cut_by: self.cut_by.min(CUT_GROUP_MAX),
            slide_ms: finite_or(self.slide_ms, DEFAULT_SLIDE_MS).clamp(0.0, SLIDE_MS_MAX),
            arp: self.arp.clamped(),
            swing_mix: finite_or(self.swing_mix, DEFAULT_SWING_MIX).clamp(0.0, 1.0),
            time_shift: finite_or(self.time_shift, 0.0).clamp(0.0, 1.0),
            ..self
        }
    }
}

impl Project {
    /// Lowest cut group that no channel except `id` uses as cut or cut by.
    pub fn free_cut_group(&self, id: ChannelId) -> Option<u8> {
        (1..=CUT_GROUP_MAX).find(|group| {
            !self.channels.iter().any(|channel| {
                channel.id != id && (channel.voice.cut == *group || channel.voice.cut_by == *group)
            })
        })
    }

    /// Channel `id`'s voice rules with FL's Cut itself turned on or off. On
    /// keeps a group the channel already cuts itself with, else puts cut and
    /// cut by on the lowest free group. Off clears both when they match.
    /// `None` when the channel is missing or every group is taken.
    pub fn cut_itself_voice(&self, id: ChannelId, on: bool) -> Option<ChannelVoice> {
        let voice = self.channel(id)?.voice;
        if on == voice.cuts_itself() {
            return Some(voice);
        }
        let group = if on { self.free_cut_group(id)? } else { 0 };
        Some(ChannelVoice {
            cut: group,
            cut_by: group,
            ..voice
        })
    }
}

/// Order in which the arpeggiator walks the held keys.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArpDirection {
    /// The arpeggiator is off; notes play as written.
    #[default]
    Off,
    /// Lowest to highest, then again.
    Up,
    /// Highest to lowest, then again.
    Down,
    /// Up then down; the top and bottom keys play once per turn.
    UpDown,
    /// Up then down; the top and bottom keys play twice in a row.
    Sticky,
    /// Any held key, at random.
    Random,
}

/// A chord the arpeggiator builds on each held key, FL's Chord preset.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArpChord {
    /// Only the keys that are held.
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

impl ArpChord {
    /// Semitones above each held key, root first. Empty when off.
    pub fn intervals(self) -> &'static [u8] {
        match self {
            Self::Off => &[],
            Self::Major => &[0, 4, 7],
            Self::Minor => &[0, 3, 7],
            Self::Major7 => &[0, 4, 7, 11],
            Self::Minor7 => &[0, 3, 7, 10],
            Self::Power => &[0, 7],
        }
    }
}

/// FL's per-channel arpeggiator.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArpSettings {
    /// Walk order; `Off` disables the arpeggiator.
    pub direction: ArpDirection,
    /// Octaves the pattern spans, 1 to `ARP_RANGE_MAX`.
    pub range: u8,
    /// Length of one arpeggio step in ticks, following the tempo.
    pub time_ticks: u32,
    /// Share of a step each note sounds, `ARP_GATE_MIN` to `ARP_GATE_MAX`.
    pub gate: f32,
    /// Times each key plays before the next, 1 to `ARP_REPEAT_MAX`.
    pub repeat: u8,
    /// Chord built on each held key.
    pub chord: ArpChord,
}

impl Default for ArpSettings {
    fn default() -> Self {
        Self {
            direction: ArpDirection::Off,
            range: 1,
            time_ticks: DEFAULT_ARP_TIME_TICKS,
            gate: DEFAULT_ARP_GATE,
            repeat: 1,
            chord: ArpChord::Off,
        }
    }
}

impl ArpSettings {
    /// Whether the arpeggiator changes how notes play.
    pub fn enabled(&self) -> bool {
        self.direction != ArpDirection::Off
    }

    /// The same settings with every value moved into range.
    pub fn clamped(self) -> Self {
        Self {
            range: self.range.clamp(1, ARP_RANGE_MAX),
            time_ticks: self
                .time_ticks
                .clamp(ARP_TIME_MIN_TICKS, ARP_TIME_MAX_TICKS),
            gate: finite_or(self.gate, DEFAULT_ARP_GATE).clamp(ARP_GATE_MIN, ARP_GATE_MAX),
            repeat: self.repeat.clamp(1, ARP_REPEAT_MAX),
            ..self
        }
    }
}

fn finite_or(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_left_out_of_files() {
        assert!(ChannelVoice::default().is_default());
        let json = serde_json::to_string(&ChannelVoice::default()).unwrap();
        let back: ChannelVoice = serde_json::from_str("{}").unwrap();
        assert_eq!(back, ChannelVoice::default());
        assert!(json.contains("\"cut\":0"));
    }

    #[test]
    fn channels_without_voice_rules_keep_their_old_layout() {
        use crate::ids::ChannelId;
        use crate::project::Channel;

        let plain = Channel::sampler(ChannelId(1), "Hat");
        let json = serde_json::to_value(&plain).unwrap();
        assert!(json.get("voice").is_none());
        let old: Channel = serde_json::from_value(json).unwrap();
        assert_eq!(old, plain);

        let mut hat = plain;
        hat.voice.cut = 1;
        hat.voice.arp.direction = ArpDirection::Sticky;
        let json = serde_json::to_string(&hat).unwrap();
        assert_eq!(serde_json::from_str::<Channel>(&json).unwrap(), hat);
    }

    #[test]
    fn note_targets_are_saved_and_old_voices_have_none() {
        let old: ChannelVoice = serde_json::from_str(r#"{"cut":1,"mono":true}"#).unwrap();
        assert_eq!(old.note_target, None);
        let routed = ChannelVoice {
            note_target: Some(MixerTrackIndex(3)),
            ..ChannelVoice::default()
        };
        assert!(!routed.is_default());
        let json = serde_json::to_string(&routed).unwrap();
        assert_eq!(serde_json::from_str::<ChannelVoice>(&json).unwrap(), routed);
    }

    #[test]
    fn cut_itself_takes_a_free_group_and_clears_it() {
        let mut project = Project::new_default();
        let first = project.channels[0].id;
        let second = project.channels[1].id;
        project.channels[1].voice.cut = 1;
        let on = project.cut_itself_voice(first, true).unwrap();
        assert!(on.cuts_itself());
        assert_eq!(on.cut, 2);
        project.channels[0].voice = on;
        assert_eq!(project.cut_itself_voice(first, true), Some(on));
        let off = project.cut_itself_voice(first, false).unwrap();
        assert_eq!((off.cut, off.cut_by), (0, 0));
        assert_eq!(
            project.cut_itself_voice(second, false).unwrap().cut,
            1,
            "off leaves a plain cut group alone"
        );
    }

    #[test]
    fn clamping_moves_values_into_range() {
        let voice = ChannelVoice {
            cut: 255,
            slide_ms: f32::NAN,
            swing_mix: 3.0,
            time_shift: -1.0,
            arp: ArpSettings {
                range: 0,
                time_ticks: 0,
                gate: 9.0,
                repeat: 0,
                ..ArpSettings::default()
            },
            ..ChannelVoice::default()
        }
        .clamped();
        assert_eq!(voice.cut, CUT_GROUP_MAX);
        assert_eq!(voice.slide_ms, DEFAULT_SLIDE_MS);
        assert_eq!(voice.swing_mix, 1.0);
        assert_eq!(voice.time_shift, 0.0);
        assert_eq!(voice.arp.range, 1);
        assert_eq!(voice.arp.time_ticks, ARP_TIME_MIN_TICKS);
        assert_eq!(voice.arp.gate, ARP_GATE_MAX);
        assert_eq!(voice.arp.repeat, 1);
    }
}
