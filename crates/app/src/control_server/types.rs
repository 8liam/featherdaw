//! Control server types.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gpui::Task;
use studio_control::{AudioProbes, Command, RequestPayload, Response, WireError};

/// What a request produced.
pub(crate) type Reply = Result<Response, WireError>;

/// One request handed from a connection thread to the main thread.
pub(crate) struct Job {
    /// What to do.
    pub(crate) payload: RequestPayload,
    /// Audio files the payload places, read on the connection thread so
    /// the main thread does no file IO for them.
    pub(crate) probes: AudioProbes,
    /// Where the answer goes. The connection thread waits on it.
    pub(crate) reply: async_channel::Sender<Reply>,
}

/// Project edits that become one undo step.
pub(crate) enum Change {
    /// One command.
    One(Command),
    /// Several commands in order, all or nothing.
    Batch {
        /// Undo label; `None` uses the default batch label.
        label: Option<String>,
        /// Commands in order.
        commands: Vec<Command>,
    },
}

impl Change {
    /// Every command in the change, in order.
    pub(crate) fn commands(&self) -> &[Command] {
        match self {
            Self::One(command) => std::slice::from_ref(command),
            Self::Batch { commands, .. } => commands,
        }
    }

    /// Every command in the change, to fill in before it applies.
    pub(crate) fn commands_mut(&mut self) -> &mut [Command] {
        match self {
            Self::One(command) => std::slice::from_mut(command),
            Self::Batch { commands, .. } => commands,
        }
    }
}

/// A request handled on the main thread.
pub(crate) enum Handled {
    /// Answered at once.
    Ready(Reply),
    /// Answered when file IO finishes.
    Later(Task<Reply>),
}

/// The listening socket. Dropping it stops accepting and removes the file.
pub(crate) struct ControlServer {
    pub(crate) path: PathBuf,
    /// Inode of the socket file this server created, so it never removes a
    /// file another instance made.
    pub(crate) inode: u64,
    pub(crate) stop: Arc<AtomicBool>,
}

/// Why the server did not start.
#[derive(Debug, thiserror::Error)]
pub(crate) enum StartError {
    /// Another running instance answers on the socket.
    #[error("another FeatherDAW instance owns {0}")]
    InUse(PathBuf),
    /// The socket could not be created.
    #[error("{path}: {source}")]
    Io {
        /// Socket path.
        path: PathBuf,
        /// Underlying failure.
        source: std::io::Error,
    },
}
