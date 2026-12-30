//! Control messages between the app and a helper: length-prefixed postcard on
//! a socket pair. Audio and events use shared memory instead.

use std::io::{self, Read, Write};

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use studio_host_common::{MainWindow, PluginDescriptor, TypedKey};
use studio_plugin::{ParamChange, ParamDescriptor, ParamId, ParamValue};

use super::config::MAX_MESSAGE_BYTES;

/// What the helper loads. The first message.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Create {
    pub(super) descriptor: PluginDescriptor,
    pub(super) params: Vec<ParamValue>,
    pub(super) blob: Vec<u8>,
    pub(super) sample_rate: u32,
    pub(super) max_block_frames: usize,
    /// Name of the shared memory.
    pub(super) memory: String,
}

/// A message from the app.
#[derive(Debug, Serialize, Deserialize)]
pub(super) enum ToHelper {
    Create(Box<Create>),
    FormatValue {
        call: u64,
        id: ParamId,
        value: f64,
    },
    SaveState {
        call: u64,
    },
    OpenEditor {
        call: u64,
        title: String,
    },
    CloseEditor,
    ParamChanged {
        id: ParamId,
        value: f64,
    },
    /// What the editor window follows in the app.
    Desk(Desk),
}

/// The part of the app's window and settings an editor window follows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Desk {
    pub(super) main: MainWindow,
    /// Characters that play notes, empty while typing to piano is off.
    pub(super) piano_keys: String,
}

/// What the helper loaded.
#[derive(Debug, Serialize, Deserialize)]
pub(super) struct Created {
    pub(super) params: Vec<ParamDescriptor>,
    pub(super) sidechain_input: bool,
    pub(super) accepts_notes: bool,
    pub(super) has_editor: bool,
}

/// Why the helper loaded nothing.
#[derive(Debug, Serialize, Deserialize)]
pub(super) enum CreateError {
    State(String),
    Failed(String),
}

/// The answer to a call.
#[derive(Debug, Serialize, Deserialize)]
pub(super) enum Reply {
    Text(String),
    State(Option<Vec<u8>>),
    Editor(Result<(), String>),
}

/// A message from the helper.
#[derive(Debug, Serialize, Deserialize)]
pub(super) enum FromHelper {
    Created(Result<Created, CreateError>),
    Reply {
        call: u64,
        reply: Reply,
    },
    /// The plugin changed parameters itself.
    Params(Vec<ParamChange>),
    /// The plugin's state after changes, for a reload after a crash.
    State(Vec<u8>),
    /// The editor window opened, closed, or got or lost the keyboard.
    Editor {
        open: bool,
        focused: bool,
    },
    /// A piano key in the editor window.
    Typed(TypedKey),
}

/// Writes one message.
pub(super) fn send<T: Serialize>(stream: &mut impl Write, message: &T) -> io::Result<()> {
    let mut frame = vec![0; size_of::<u32>()];
    frame = postcard::to_extend(message, frame).map_err(io::Error::other)?;
    let length = u32::try_from(frame.len() - size_of::<u32>()).map_err(io::Error::other)?;
    frame[..size_of::<u32>()].copy_from_slice(&length.to_le_bytes());
    stream.write_all(&frame)
}

/// Reads one message.
pub(super) fn receive<T: DeserializeOwned>(stream: &mut impl Read) -> io::Result<T> {
    let mut length = [0; size_of::<u32>()];
    stream.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_MESSAGE_BYTES {
        return Err(io::Error::other("the message is too long"));
    }
    let mut frame = vec![0; length];
    stream.read_exact(&mut frame)?;
    postcard::from_bytes(&frame).map_err(io::Error::other)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "test")]
mod tests {
    use studio_plugin::ParamChangeKind;

    use super::*;

    #[test]
    fn messages_round_trip() {
        let mut bytes = Vec::new();
        let sent = ToHelper::ParamChanged {
            id: ParamId(7),
            value: 0.25,
        };
        send(&mut bytes, &sent).unwrap();
        let change = ParamChange {
            id: ParamId(1),
            value: f64::NAN,
            kind: ParamChangeKind::Begin,
        };
        send(&mut bytes, &FromHelper::Params(vec![change])).unwrap();
        let mut reader = bytes.as_slice();
        assert!(matches!(
            receive(&mut reader).unwrap(),
            ToHelper::ParamChanged { id: ParamId(7), value } if value == 0.25
        ));
        let FromHelper::Params(changes) = receive(&mut reader).unwrap() else {
            unreachable!("params were sent");
        };
        assert!(changes[0].value.is_nan());
        assert!(receive::<ToHelper>(&mut reader).is_err(), "end of stream");
    }
}
