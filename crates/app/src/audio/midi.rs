//! MIDI input discovery and the callback-to-UI event queue.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use midir::{Ignore, MidiInput, MidiInputConnection, MidiOutput, MidiOutputConnection};
use studio_plugin::pitch_bend_from_midi;

/// Events waiting for the UI thread. Losing one releases every held note,
/// and an MPE controller sends thousands a second.
const QUEUE_CAPACITY: usize = 8192;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Message {
    NoteOn {
        key: u8,
        velocity: f32,
    },
    NoteOff(u8),
    Sustain(bool),
    AllNotesOff,
    /// The pitch wheel.
    PitchBend {
        /// -1.0 (full down) to 1.0 (full up); 0.0 is centered.
        value: f32,
        /// The 14-bit value, 0 to 16383; 8192 is centered.
        raw: u16,
    },
    /// Channel pressure, 0.0 to 1.0.
    Pressure(f32),
    /// Any control change except sustain and the all-notes-off messages.
    Controller {
        cc: u8,
        value: u8,
    },
}

pub(crate) fn parse(data: &[u8]) -> Option<(u8, Message)> {
    let (status, key, value) = match *data {
        // Channel pressure is the one message read here with one data byte.
        [status @ 0xd0..=0xdf, pressure @ 0..=127] => {
            let pressure = f32::from(pressure) / 127.0;
            return Some((status & 0x0f, Message::Pressure(pressure)));
        }
        [status, key, value] => (status, key, value),
        _ => return None,
    };
    if key > 127 || value > 127 {
        return None;
    }
    let message = match (status & 0xf0, key, value) {
        (0x80, _, _) | (0x90, _, 0) => Message::NoteOff(key),
        (0x90, _, _) => Message::NoteOn {
            key,
            velocity: f32::from(value) / 127.0,
        },
        (0xb0, 64, _) => Message::Sustain(value >= 64),
        (0xb0, 120 | 123, _) => Message::AllNotesOff,
        (0xb0, cc, value) => Message::Controller { cc, value },
        // The first data byte is the least significant seven bits.
        (0xe0, lsb, msb) => Message::PitchBend {
            value: pitch_bend_from_midi(lsb, msb),
            raw: u16::from(msb) << 7 | u16::from(lsb),
        },
        _ => return None,
    };
    Some((status & 0x0f, message))
}

pub(crate) struct Event {
    pub(crate) port: u64,
    pub(crate) channel: u8,
    pub(crate) message: Message,
    pub(crate) received_at: Instant,
}

pub(crate) fn ports() -> Result<Vec<(String, String)>, midir::InitError> {
    let input = MidiInput::new("FeatherDAW discovery")?;
    Ok(input
        .ports()
        .iter()
        .filter_map(|port| Some((port.id(), input.port_name(port).ok()?)))
        .collect())
}

pub(crate) struct Inputs {
    sender: async_channel::Sender<Event>,
    selected: Option<Vec<String>>,
    /// Port id to token, port name and connection.
    connections: HashMap<String, (u64, String, MidiInputConnection<()>)>,
    next_token: u64,
    overflow: Arc<AtomicBool>,
}

impl Inputs {
    pub(crate) fn new(selected: Option<Vec<String>>) -> (Self, async_channel::Receiver<Event>) {
        let (sender, receiver) = async_channel::bounded(QUEUE_CAPACITY);
        (
            Self {
                sender,
                selected,
                connections: HashMap::new(),
                next_token: 0,
                overflow: Arc::new(AtomicBool::new(false)),
            },
            receiver,
        )
    }

    pub(crate) fn select(&mut self, selected: Option<Vec<String>>) {
        self.selected = selected;
    }

    pub(crate) fn overflowed(&self) -> bool {
        self.overflow.swap(false, Ordering::AcqRel)
    }

    pub(crate) fn connected(&self, token: u64) -> bool {
        self.connections.values().any(|(id, _, _)| *id == token)
    }

    /// The name of the connected port with `token`.
    pub(crate) fn name(&self, token: u64) -> Option<&str> {
        self.connections
            .values()
            .find(|(id, _, _)| *id == token)
            .map(|(_, name, _)| name.as_str())
    }

    /// The names of every connected port.
    pub(crate) fn names(&self) -> HashSet<String> {
        self.connections
            .values()
            .map(|(_, name, _)| name.clone())
            .collect()
    }

    pub(crate) fn refresh(&mut self) -> HashSet<u64> {
        let Ok(input) = MidiInput::new("FeatherDAW discovery") else {
            return HashSet::new();
        };
        let available: HashMap<_, _> = input
            .ports()
            .into_iter()
            .map(|port| (port.id(), port))
            .filter(|(id, _)| {
                self.selected
                    .as_ref()
                    .is_none_or(|selected| selected.contains(id))
            })
            .collect();
        let mut removed = HashSet::new();
        self.connections.retain(|id, (token, _, _)| {
            if available.contains_key(id) {
                return true;
            }
            removed.insert(*token);
            false
        });
        for (id, port) in available {
            if self.connections.contains_key(&id) {
                continue;
            }
            let Ok(mut input) = MidiInput::new("FeatherDAW") else {
                continue;
            };
            let name = input.port_name(&port).unwrap_or_default();
            input.ignore(Ignore::All);
            let sender = self.sender.clone();
            let overflow = self.overflow.clone();
            let token = self.next_token;
            self.next_token += 1;
            if let Ok(connection) = input.connect(
                &port,
                "FeatherDAW",
                move |_, data, _| {
                    if let Some((channel, message)) = parse(data)
                        && sender
                            .try_send(Event {
                                port: token,
                                channel,
                                message,
                                received_at: Instant::now(),
                            })
                            .is_err()
                    {
                        overflow.store(true, Ordering::Release);
                    }
                },
                (),
            ) {
                self.connections.insert(id, (token, name, connection));
            }
        }
        removed
    }
}

/// MIDI outputs of the connected input devices, for controller feedback.
/// A device's output is the output port named as its input port.
#[derive(Default)]
pub(crate) struct Outputs {
    /// Port name to connection.
    connections: HashMap<String, MidiOutputConnection>,
}

impl Outputs {
    /// Connects the output of every device in `names` that has one, and
    /// drops the outputs of devices that went away.
    pub(crate) fn refresh(&mut self, names: &HashSet<String>) {
        self.connections.retain(|name, _| names.contains(name));
        if names.iter().all(|name| self.connections.contains_key(name)) {
            return;
        }
        let Ok(discovery) = MidiOutput::new("FeatherDAW discovery") else {
            return;
        };
        for port in discovery.ports() {
            let Ok(name) = discovery.port_name(&port) else {
                continue;
            };
            if !names.contains(&name) || self.connections.contains_key(&name) {
                continue;
            }
            let Ok(output) = MidiOutput::new("FeatherDAW") else {
                continue;
            };
            match output.connect(&port, "FeatherDAW feedback") {
                Ok(connection) => {
                    self.connections.insert(name, connection);
                }
                Err(error) => tracing::debug!(%error, "MIDI output not opened"),
            }
        }
    }

    /// Sends `message` to the output of device `name`, or with `None` to
    /// every connected output.
    pub(crate) fn send(&mut self, name: Option<&str>, message: &[u8]) {
        for (port, connection) in &mut self.connections {
            if name.is_some_and(|name| name != port) {
                continue;
            }
            if let Err(error) = connection.send(message) {
                tracing::debug!(%error, "MIDI feedback not sent");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_voice_messages_keep_velocity_and_decode_zero_velocity_release() {
        assert_eq!(
            parse(&[0x93, 60, 64]),
            Some((
                3,
                Message::NoteOn {
                    key: 60,
                    velocity: 64.0 / 127.0,
                }
            ))
        );
        assert_eq!(parse(&[0x93, 60, 0]), Some((3, Message::NoteOff(60))));
        assert_eq!(parse(&[0x83, 60, 100]), Some((3, Message::NoteOff(60))));
        assert_eq!(parse(&[0xb1, 64, 127]), Some((1, Message::Sustain(true))));
        assert_eq!(parse(&[0xb1, 64, 63]), Some((1, Message::Sustain(false))));
        assert_eq!(
            parse(&[0xb2, 7, 100]),
            Some((2, Message::Controller { cc: 7, value: 100 }))
        );
        assert_eq!(parse(&[0xb2, 123, 0]), Some((2, Message::AllNotesOff)));
        assert_eq!(parse(&[0xd4, 127]), Some((4, Message::Pressure(1.0))));
        assert_eq!(parse(&[0xd4, 200]), None);
        assert_eq!(parse(&[0x91, 60]), None);
        assert_eq!(parse(&[0x91, 60, 255]), None);
        assert_eq!(parse(&[0xf0, 0, 0]), None);
    }

    fn bend(data: &[u8]) -> (u8, f32) {
        let parsed = parse(data);
        let Some((channel, Message::PitchBend { value, raw })) = parsed else {
            assert_eq!(parsed, None, "{data:?} is not a pitch bend");
            return (u8::MAX, f32::NAN);
        };
        assert_eq!(raw, u16::from(data[2]) << 7 | u16::from(data[1]));
        (channel, value)
    }

    #[test]
    fn pitch_bend_reads_fourteen_bits_least_significant_first() {
        assert_eq!(bend(&[0xe0, 0x00, 0x40]), (0, 0.0));
        assert_eq!(bend(&[0xe5, 0x00, 0x40]), (5, 0.0));
        assert_eq!(bend(&[0xe0, 0x00, 0x00]).1, -1.0);
        assert_eq!(bend(&[0xe0, 0x7f, 0x7f]).1, 1.0);
        // Swapped bytes would read these the other way round.
        assert!(bend(&[0xe0, 0x7f, 0x00]).1 < -0.98);
        assert!(bend(&[0xe0, 0x00, 0x7f]).1 > 0.98);
        // One step of the low byte moves the value off center.
        let fine = bend(&[0xe0, 0x01, 0x40]).1;
        assert!(fine > 0.0 && fine < 0.001);
        assert_eq!(parse(&[0xe0, 0x80, 0x40]), None);
    }
}
