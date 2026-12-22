//! MIDI input discovery and the callback-to-UI event queue.

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use midir::{Ignore, MidiInput, MidiOutput};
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

/// A MIDI input port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Port {
    pub(crate) id: String,
    pub(crate) name: String,
}

/// Takes the raw bytes of each message, on the backend's thread.
pub(crate) type OnMessage = Box<dyn FnMut(&[u8]) + Send>;
/// Sends raw bytes. False when they could not be sent.
pub(crate) type SendMessage = Box<dyn FnMut(&[u8]) -> bool>;

/// The system's MIDI ports. Tests plug and unplug made-up ones.
pub(crate) trait Backend {
    /// The input ports there are now, or `None` when they cannot be listed.
    fn inputs(&self) -> Option<Vec<Port>>;
    /// Listens to an input port until the returned value is dropped.
    fn connect_input(&self, id: &str, on_message: OnMessage) -> Option<Box<dyn Any>>;
    /// Opens the output port called `name`, if there is one.
    fn connect_output(&self, name: &str) -> Option<SendMessage>;
}

/// The system's MIDI devices, through midir.
pub(crate) struct Midir;

impl Backend for Midir {
    fn inputs(&self) -> Option<Vec<Port>> {
        let input = MidiInput::new("FeatherDAW discovery").ok()?;
        Some(
            input
                .ports()
                .iter()
                .map(|port| Port {
                    id: port.id(),
                    name: input.port_name(port).unwrap_or_default(),
                })
                .collect(),
        )
    }

    fn connect_input(&self, id: &str, mut on_message: OnMessage) -> Option<Box<dyn Any>> {
        let mut input = MidiInput::new("FeatherDAW").ok()?;
        input.ignore(Ignore::All);
        let port = input.ports().into_iter().find(|port| port.id() == id)?;
        let connection = input
            .connect(&port, "FeatherDAW", move |_, data, _| on_message(data), ())
            .ok()?;
        Some(Box::new(connection))
    }

    fn connect_output(&self, name: &str) -> Option<SendMessage> {
        let output = MidiOutput::new("FeatherDAW").ok()?;
        let port = output
            .ports()
            .into_iter()
            .find(|port| output.port_name(port).is_ok_and(|found| found == name))?;
        match output.connect(&port, "FeatherDAW feedback") {
            Ok(mut connection) => Some(Box::new(move |message| connection.send(message).is_ok())),
            Err(error) => {
                tracing::debug!(%error, "MIDI output not opened");
                None
            }
        }
    }
}

struct Connected {
    token: u64,
    name: String,
    /// Dropping it closes the port.
    _connection: Box<dyn Any>,
}

pub(crate) struct Inputs {
    sender: async_channel::Sender<Event>,
    backend: Rc<dyn Backend>,
    selected: Option<Vec<String>>,
    /// By port id.
    connections: HashMap<String, Connected>,
    /// The name each selected port had when last seen. Some systems give a
    /// device a new port id when it is plugged in again.
    names: HashMap<String, String>,
    next_token: u64,
    overflow: Arc<AtomicBool>,
}

impl Inputs {
    pub(crate) fn new(
        backend: Rc<dyn Backend>,
        selected: Option<Vec<String>>,
    ) -> (Self, async_channel::Receiver<Event>) {
        let (sender, receiver) = async_channel::bounded(QUEUE_CAPACITY);
        (
            Self {
                sender,
                backend,
                selected,
                connections: HashMap::new(),
                names: HashMap::new(),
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
        self.connections.values().any(|port| port.token == token)
    }

    /// The name of the connected port with `token`.
    pub(crate) fn name(&self, token: u64) -> Option<&str> {
        self.connections
            .values()
            .find(|port| port.token == token)
            .map(|port| port.name.as_str())
    }

    /// The names of every connected port.
    pub(crate) fn names(&self) -> HashSet<String> {
        self.connections
            .values()
            .map(|port| port.name.clone())
            .collect()
    }

    /// Whether the settings ask for `port`, by its id or, when no port has
    /// a selected id any more, by the name that id had.
    fn wants(&self, port: &Port, available: &[Port]) -> bool {
        let Some(selected) = &self.selected else {
            return true;
        };
        selected.iter().any(|id| {
            *id == port.id
                || (!available.iter().any(|other| other.id == *id)
                    && self.names.get(id) == Some(&port.name))
        })
    }

    /// Connects ports that appeared and drops those that went away. Returns
    /// the tokens of the dropped ones.
    pub(crate) fn refresh(&mut self) -> HashSet<u64> {
        let Some(available) = self.backend.inputs() else {
            return HashSet::new();
        };
        for port in &available {
            if self
                .selected
                .as_ref()
                .is_some_and(|selected| selected.contains(&port.id))
            {
                self.names.insert(port.id.clone(), port.name.clone());
            }
        }
        let wanted: Vec<&Port> = available
            .iter()
            .filter(|port| self.wants(port, &available))
            .collect();
        let mut removed = HashSet::new();
        self.connections.retain(|id, connected| {
            let kept = wanted.iter().any(|port| port.id == *id);
            if !kept {
                removed.insert(connected.token);
            }
            kept
        });
        for port in wanted {
            if self.connections.contains_key(&port.id) {
                continue;
            }
            let token = self.next_token;
            self.next_token += 1;
            // Tried again on the next refresh when it fails.
            if let Some(connection) = self.backend.connect_input(&port.id, self.on_message(token)) {
                self.connections.insert(
                    port.id.clone(),
                    Connected {
                        token,
                        name: port.name.clone(),
                        _connection: connection,
                    },
                );
            }
        }
        removed
    }

    /// Queues the messages of the port with `token`.
    fn on_message(&self, token: u64) -> OnMessage {
        let sender = self.sender.clone();
        let overflow = self.overflow.clone();
        Box::new(move |data| {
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
        })
    }
}

/// MIDI outputs of the connected input devices, for controller feedback.
/// A device's output is the output port named as its input port.
pub(crate) struct Outputs {
    backend: Rc<dyn Backend>,
    /// By port name.
    connections: HashMap<String, SendMessage>,
}

impl Outputs {
    pub(crate) fn new(backend: Rc<dyn Backend>) -> Self {
        Self {
            backend,
            connections: HashMap::new(),
        }
    }

    /// Connects the output of every device in `names` that has one, and
    /// drops the outputs of devices that went away.
    pub(crate) fn refresh(&mut self, names: &HashSet<String>) {
        self.connections.retain(|name, _| names.contains(name));
        for name in names {
            if !self.connections.contains_key(name)
                && let Some(output) = self.backend.connect_output(name)
            {
                self.connections.insert(name.clone(), output);
            }
        }
    }

    /// Sends `message` to the output of device `name`, or with `None` to
    /// every connected output.
    pub(crate) fn send(&mut self, name: Option<&str>, message: &[u8]) {
        for (port, send) in &mut self.connections {
            if name.is_some_and(|name| name != port) {
                continue;
            }
            if !send(message) {
                tracing::debug!(port, "MIDI feedback not sent");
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
