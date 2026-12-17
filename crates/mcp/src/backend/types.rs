//! Backend state and status types.

use std::path::PathBuf;

use serde::Serialize;
use studio_control::Session;

use super::live::LiveClient;

/// Which backend serves requests.
pub(super) enum Backend {
    /// The running app, over its control socket.
    Live(LiveClient),
    /// A project held in process.
    Headless {
        /// The project, its file and history.
        session: Box<Session>,
        /// Set after a lost live session until a project is opened or created.
        needs_open: bool,
    },
}

/// Mode as reported to clients.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ModeName {
    /// Edits go to the running app.
    Live,
    /// Edits go to a project held by this server.
    Headless,
}

/// What `connection_status` returns.
#[derive(Debug, Clone, Serialize)]
pub struct ConnectionStatus {
    /// Current mode.
    pub mode: ModeName,
    /// Where the app's control socket lives.
    pub socket_path: Option<PathBuf>,
    /// File of the open project, if it has one.
    pub project_path: Option<PathBuf>,
    /// Unsaved changes.
    pub dirty: bool,
    /// Steps available to undo.
    pub undo_steps: usize,
    /// True when the app was lost and a project must be opened before editing.
    pub needs_open: bool,
    /// The running app's audio engine: device, whether it runs, sample
    /// rate, time since the last device callback and the master peak.
    /// Absent in headless mode.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub engine: Option<studio_control::EngineHealth>,
    /// What to do next.
    pub hint: &'static str,
}
