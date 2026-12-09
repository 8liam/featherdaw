//! MIDI input discovery and the callback-to-UI event queue.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use midir::{Ignore, MidiInput, MidiInputConnection};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Message {
    NoteOn { key: u8, velocity: f32 },
    NoteOff(u8),
    Sustain(bool),
    AllNotesOff,
}

pub(crate) fn parse(data: &[u8]) -> Option<(u8, Message)> {
    let &[status, key, value] = data else {
        return None;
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
    let input = MidiInput::new("openstudio discovery")?;
    Ok(input
        .ports()
        .iter()
        .filter_map(|port| Some((port.id(), input.port_name(port).ok()?)))
        .collect())
}

pub(crate) struct Inputs {
    sender: async_channel::Sender<Event>,
    selected: Option<Vec<String>>,
    connections: HashMap<String, (u64, MidiInputConnection<()>)>,
    next_token: u64,
    overflow: Arc<AtomicBool>,
}

impl Inputs {
    pub(crate) fn new(selected: Option<Vec<String>>) -> (Self, async_channel::Receiver<Event>) {
        let (sender, receiver) = async_channel::bounded(1024);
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
        self.connections.values().any(|(id, _)| *id == token)
    }

    pub(crate) fn refresh(&mut self) -> HashSet<u64> {
        let Ok(input) = MidiInput::new("openstudio discovery") else {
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
        self.connections.retain(|id, (token, _)| {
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
            let Ok(mut input) = MidiInput::new("openstudio") else {
                continue;
            };
            input.ignore(Ignore::All);
            let sender = self.sender.clone();
            let overflow = self.overflow.clone();
            let token = self.next_token;
            self.next_token += 1;
            if let Ok(connection) = input.connect(
                &port,
                "openstudio",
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
                self.connections.insert(id, (token, connection));
            }
        }
        removed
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
        assert_eq!(parse(&[0x91, 60]), None);
        assert_eq!(parse(&[0x91, 60, 255]), None);
        assert_eq!(parse(&[0xe1, 0, 64]), None);
        assert_eq!(parse(&[0xf0, 0, 0]), None);
    }
}
