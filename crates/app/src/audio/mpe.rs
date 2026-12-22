//! Reads MPE (MIDI Polyphonic Expression) zones: which channels carry one
//! note each, and what their bend, pressure and slide mean for that note.

use std::collections::{HashMap, HashSet};

use studio_core::{ExpressionKind, MPE_MEMBERS_MAX, MpeMode, MpeSettings};

use super::midi::Message;

/// Channel 1, the lower zone's master.
const LOWER_MASTER: u8 = 0;
/// Channel 16, the upper zone's master.
const UPPER_MASTER: u8 = 15;
/// Member channels two zones can share.
const SHARED_MEMBERS: u8 = 14;
/// MPE slide.
const CC_TIMBRE: u8 = 74;
const CC_DATA_ENTRY: u8 = 6;
const CC_RPN_LSB: u8 = 100;
const CC_RPN_MSB: u8 = 101;
/// Registered parameter 0: pitch bend range, in semitones.
const RPN_BEND_RANGE: (u8, u8) = (0, 0);
/// Registered parameter 6: the MPE Configuration Message, whose data is the
/// zone's member count.
const RPN_MPE_CONFIGURATION: (u8, u8) = (0, 6);

/// What a MIDI message means to MPE.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Reading {
    /// Ordinary MIDI.
    Plain,
    /// It set up MPE and means nothing else.
    Setup,
    /// It changes the note on its channel. Bend is in semitones, the others
    /// 0 to 1.
    Note { kind: ExpressionKind, value: f32 },
}

#[derive(Clone, Copy)]
struct Channel {
    /// The registered parameter data entry sets, most significant byte
    /// first; 127 is none.
    rpn: (u8, u8),
    /// Pitch bend, -1 to 1.
    bend: f32,
    pressure: f32,
    timbre: f32,
}

impl Default for Channel {
    fn default() -> Self {
        Self {
            rpn: (127, 127),
            bend: 0.0,
            pressure: ExpressionKind::Pressure.neutral(),
            timbre: ExpressionKind::Timbre.neutral(),
        }
    }
}

/// A zone a controller announced.
#[derive(Clone, Copy, Default)]
struct Zone {
    /// 0 is no zone.
    members: u8,
    /// Semitones of a full bend the controller asked for.
    bend_range: Option<u8>,
}

#[derive(Default)]
struct Port {
    lower: Zone,
    upper: Zone,
    channels: [Channel; 16],
}

impl Port {
    /// The zones in effect under `settings`, lower first.
    fn zones(&self, settings: MpeSettings) -> [Zone; 2] {
        let manual = Zone {
            members: settings.members,
            bend_range: None,
        };
        match settings.mode {
            MpeMode::Auto => [self.lower, self.upper],
            MpeMode::Off => [Zone::default(); 2],
            MpeMode::Lower => [manual, Zone::default()],
            MpeMode::Upper => [Zone::default(), manual],
        }
    }

    /// The master channel and semitones of a full bend for member channel
    /// `channel`, or `None` when it is no member.
    fn member(&self, channel: u8, settings: MpeSettings) -> Option<(u8, f32)> {
        let [lower, upper] = self.zones(settings);
        let (master, zone) = if (1..=lower.members).contains(&channel) {
            (LOWER_MASTER, lower)
        } else if (UPPER_MASTER - upper.members..UPPER_MASTER).contains(&channel) {
            (UPPER_MASTER, upper)
        } else {
            return None;
        };
        let range = zone.bend_range.unwrap_or(settings.bend_range);
        Some((master, f32::from(range)))
    }

    /// Applies data entry `value` on `channel`. Returns whether it set up
    /// MPE.
    fn data_entry(&mut self, channel: u8, value: u8) -> bool {
        match (self.channels[usize::from(channel)].rpn, channel) {
            (RPN_MPE_CONFIGURATION, LOWER_MASTER | UPPER_MASTER) => {
                let zone = Zone {
                    members: value.min(MPE_MEMBERS_MAX),
                    bend_range: None,
                };
                let (changed, other) = if channel == LOWER_MASTER {
                    (&mut self.lower, &mut self.upper)
                } else {
                    (&mut self.upper, &mut self.lower)
                };
                *changed = zone;
                // The newer zone takes the channels both want.
                other.members = other
                    .members
                    .min(SHARED_MEMBERS.saturating_sub(zone.members));
                true
            }
            (RPN_BEND_RANGE, _) => {
                let announced = MpeSettings {
                    mode: MpeMode::Auto,
                    ..MpeSettings::default()
                };
                let zone = match self.member(channel, announced) {
                    Some((LOWER_MASTER, _)) => &mut self.lower,
                    Some(_) => &mut self.upper,
                    None => return false,
                };
                zone.bend_range = Some(value);
                true
            }
            _ => false,
        }
    }
}

/// MPE state of every input port.
#[derive(Default)]
pub(crate) struct Mpe {
    ports: HashMap<u64, Port>,
}

impl Mpe {
    /// Takes in `message` from `channel` (0 to 15) of `port`.
    pub(crate) fn read(
        &mut self,
        port: u64,
        channel: u8,
        message: Message,
        settings: MpeSettings,
    ) -> Reading {
        let port = self.ports.entry(port).or_default();
        let state = &mut port.channels[usize::from(channel)];
        let kind = match message {
            Message::PitchBend { value, .. } => {
                state.bend = value;
                ExpressionKind::Bend
            }
            Message::Pressure(value) => {
                state.pressure = value;
                ExpressionKind::Pressure
            }
            Message::Controller { cc, value } => match cc {
                CC_TIMBRE => {
                    state.timbre = timbre(value);
                    ExpressionKind::Timbre
                }
                CC_RPN_MSB => {
                    state.rpn.0 = value;
                    return Reading::Plain;
                }
                CC_RPN_LSB => {
                    state.rpn.1 = value;
                    return Reading::Plain;
                }
                CC_DATA_ENTRY if port.data_entry(channel, value) => return Reading::Setup,
                _ => return Reading::Plain,
            },
            _ => return Reading::Plain,
        };
        match port.member(channel, settings) {
            Some((_, range)) => Reading::Note {
                kind,
                value: port.channels[usize::from(channel)].value(kind, range),
            },
            None => Reading::Plain,
        }
    }

    /// The expression a note starting on `channel` begins with: every value
    /// the controller moved off neutral.
    pub(crate) fn current(
        &self,
        port: u64,
        channel: u8,
        settings: MpeSettings,
    ) -> Vec<(ExpressionKind, f32)> {
        let Some(port) = self.ports.get(&port) else {
            return Vec::new();
        };
        let Some((_, range)) = port.member(channel, settings) else {
            return Vec::new();
        };
        let state = port.channels[usize::from(channel)];
        ExpressionKind::ALL
            .into_iter()
            .map(|kind| (kind, state.value(kind, range)))
            .filter(|(kind, value)| *value != kind.neutral())
            .collect()
    }

    /// The channel whose pedal and all-notes-off reach the notes on
    /// `channel`: the zone master for a member, else the channel itself.
    pub(crate) fn master(&self, port: u64, channel: u8, settings: MpeSettings) -> u8 {
        self.ports
            .get(&port)
            .and_then(|port| port.member(channel, settings))
            .map_or(channel, |(master, _)| master)
    }

    /// Forgets the state of disconnected ports.
    pub(crate) fn forget(&mut self, removed: &HashSet<u64>) {
        self.ports.retain(|port, _| !removed.contains(port));
    }
}

impl Channel {
    fn value(self, kind: ExpressionKind, bend_range: f32) -> f32 {
        match kind {
            ExpressionKind::Bend => self.bend * bend_range,
            ExpressionKind::Pressure => self.pressure,
            ExpressionKind::Timbre => self.timbre,
        }
    }
}

/// CC74 as 0 to 1, with 64 exactly in the middle.
fn timbre(value: u8) -> f32 {
    let value = f32::from(value);
    if value <= 64.0 {
        value / 128.0
    } else {
        0.5 + (value - 64.0) / 126.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::midi::parse;

    const PORT: u64 = 3;

    fn feed(mpe: &mut Mpe, data: &[u8], settings: MpeSettings) -> Reading {
        let (channel, message) = parse(data).expect("a channel message");
        mpe.read(PORT, channel, message, settings)
    }

    /// Sends registered parameter `rpn` with `data` on `channel`.
    fn rpn(mpe: &mut Mpe, channel: u8, rpn: (u8, u8), data: u8, settings: MpeSettings) -> Reading {
        feed(mpe, &[0xb0 | channel, 101, rpn.0], settings);
        feed(mpe, &[0xb0 | channel, 100, rpn.1], settings);
        feed(mpe, &[0xb0 | channel, 6, data], settings)
    }

    fn note(kind: ExpressionKind, value: f32) -> Reading {
        Reading::Note { kind, value }
    }

    fn manual(mode: MpeMode, members: u8, bend_range: u8) -> MpeSettings {
        MpeSettings {
            mode,
            members,
            bend_range,
        }
    }

    #[test]
    fn auto_reads_plain_midi_until_a_zone_is_announced() {
        let mut mpe = Mpe::default();
        let auto = MpeSettings::default();
        let full = [0xe1, 0x7f, 0x7f];
        assert_eq!(feed(&mut mpe, &full, auto), Reading::Plain);
        assert_eq!(rpn(&mut mpe, 0, (0, 6), 15, auto), Reading::Setup);
        assert_eq!(
            feed(&mut mpe, &full, auto),
            note(ExpressionKind::Bend, 48.0)
        );
        // The master bends the whole zone, so it stays an ordinary wheel.
        assert_eq!(feed(&mut mpe, &[0xe0, 0x7f, 0x7f], auto), Reading::Plain);
        // Zero members takes the zone away.
        assert_eq!(rpn(&mut mpe, 0, (0, 6), 0, auto), Reading::Setup);
        assert_eq!(feed(&mut mpe, &full, auto), Reading::Plain);
    }

    #[test]
    fn both_zones_share_the_channels_and_the_newer_wins() {
        let mut mpe = Mpe::default();
        let auto = MpeSettings::default();
        rpn(&mut mpe, 0, (0, 6), 10, auto);
        rpn(&mut mpe, 15, (0, 6), 7, auto);
        let masters: Vec<u8> = (0..16)
            .map(|channel| mpe.master(PORT, channel, auto))
            .collect();
        assert_eq!(
            masters,
            [0, 0, 0, 0, 0, 0, 0, 0, 15, 15, 15, 15, 15, 15, 15, 15]
        );
        // A member channel cannot announce a zone.
        assert_eq!(rpn(&mut mpe, 3, (0, 6), 2, auto), Reading::Plain);
    }

    #[test]
    fn a_member_bend_range_message_applies_to_its_whole_zone() {
        let mut mpe = Mpe::default();
        let auto = MpeSettings::default();
        rpn(&mut mpe, 0, (0, 6), 15, auto);
        assert_eq!(rpn(&mut mpe, 1, (0, 0), 24, auto), Reading::Setup);
        assert_eq!(
            feed(&mut mpe, &[0xe5, 0x00, 0x00], auto),
            note(ExpressionKind::Bend, -24.0)
        );
    }

    #[test]
    fn a_manual_zone_needs_no_announcement() {
        let mut mpe = Mpe::default();
        let lower = manual(MpeMode::Lower, 4, 12);
        assert_eq!(
            feed(&mut mpe, &[0xe4, 0x7f, 0x7f], lower),
            note(ExpressionKind::Bend, 12.0)
        );
        assert_eq!(feed(&mut mpe, &[0xe5, 0x7f, 0x7f], lower), Reading::Plain);
        let upper = manual(MpeMode::Upper, 4, 12);
        assert_eq!(feed(&mut mpe, &[0xda, 127], upper), Reading::Plain);
        assert_eq!(
            feed(&mut mpe, &[0xdb, 127], upper),
            note(ExpressionKind::Pressure, 1.0)
        );
        // Off wins over an announced zone.
        rpn(&mut mpe, 0, (0, 6), 15, MpeSettings::default());
        let off = manual(MpeMode::Off, 15, 48);
        assert_eq!(feed(&mut mpe, &[0xd1, 127], off), Reading::Plain);
    }

    #[test]
    fn a_new_note_starts_with_the_state_of_its_channel_only() {
        let mut mpe = Mpe::default();
        let lower = manual(MpeMode::Lower, 15, 48);
        feed(&mut mpe, &[0xe1, 0x00, 0x60], lower);
        feed(&mut mpe, &[0xb1, 74, 127], lower);
        feed(&mut mpe, &[0xb1, 74, 64], lower);
        feed(&mut mpe, &[0xd2, 127], lower);
        assert_eq!(
            mpe.current(PORT, 1, lower),
            [(ExpressionKind::Bend, 4096.0 / 8191.0 * 48.0)]
        );
        assert_eq!(
            mpe.current(PORT, 2, lower),
            [(ExpressionKind::Pressure, 1.0)]
        );
        assert!(mpe.current(PORT, 3, lower).is_empty());
        mpe.forget(&HashSet::from([PORT]));
        assert!(mpe.current(PORT, 2, lower).is_empty());
    }

    #[test]
    fn slide_covers_the_range_with_64_in_the_middle() {
        assert_eq!([timbre(0), timbre(64), timbre(127)], [0.0, 0.5, 1.0]);
    }
}
