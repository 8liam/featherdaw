//! Control server constants.

use std::time::Duration;

use studio_control::ErrorCode;

/// Environment variable that turns the control socket off when set to
/// `DISABLED_VALUE`.
pub(crate) const ENV_VAR: &str = "OPENSTUDIO_CONTROL";
/// Value of `ENV_VAR` that disables the socket.
pub(crate) const DISABLED_VALUE: &str = "0";
/// Longest request line accepted, in bytes, without the newline.
pub(crate) const MAX_LINE_BYTES: usize = studio_control::protocol_config::MAX_LINE_BYTES;
/// Requests waiting for the main thread before clients block.
pub(crate) const JOB_QUEUE: usize = 64;
/// Suffix of the socket's temporary name while its permissions are set,
/// before it is linked into place.
pub(crate) const TEMP_SUFFIX: &str = "tmp";
/// Connections served at once. Further ones are closed at accept.
pub(crate) const MAX_CONNECTIONS: usize = 16;
/// How long a connection may sit without sending a line before it is
/// closed. Long, because an MCP server keeps its connection open between
/// tool calls; it reconnects when the next write fails.
pub(crate) const IDLE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// Name of the thread that accepts connections.
pub(crate) const ACCEPT_THREAD: &str = "control-accept";
/// Name of each connection thread.
pub(crate) const CLIENT_THREAD: &str = "control-client";
/// Id used in a reply to a line that has no readable id.
pub(crate) const UNKNOWN_ID: u64 = 0;
/// JSON field holding the request id.
pub(crate) const ID_FIELD: &str = "id";
/// Hint bar prefix for edits that arrive over the socket.
pub(crate) const HINT_PREFIX: &str = "Remote:";
/// Hint bar prefix for remote undo and redo.
pub(crate) const UNDO_HINT_PREFIX: &str = "Remote undo:";
/// Hint bar prefix for remote redo.
pub(crate) const REDO_HINT_PREFIX: &str = "Remote redo:";

/// A failure the app reports itself, with its wire code and message.
pub(crate) struct Refusal {
    pub(crate) code: ErrorCode,
    pub(crate) message: &'static str,
}

/// A request other than `hello` came first.
pub(crate) const NOT_GREETED: Refusal = Refusal {
    code: ErrorCode::Protocol,
    message: "send hello first",
};
/// The line is not UTF-8.
pub(crate) const NOT_UTF8: Refusal = Refusal {
    code: ErrorCode::Protocol,
    message: "request line is not valid UTF-8",
};
/// The main thread is gone, so nothing can be applied.
pub(crate) const APP_GONE: Refusal = Refusal {
    code: ErrorCode::Unavailable,
    message: "the app is shutting down",
};
/// Open or new would discard unsaved changes.
pub(crate) const UNSAVED: Refusal = Refusal {
    code: ErrorCode::Unavailable,
    message: "the open project has unsaved changes; save it first",
};
/// The app has no new-project flow to drive.
pub(crate) const NEW_UNSUPPORTED: Refusal = Refusal {
    code: ErrorCode::Unavailable,
    message: "the running app cannot start a new project over the socket; use open_project",
};
/// A pattern selection named a pattern that does not exist.
pub(crate) const NO_PATTERN: Refusal = Refusal {
    code: ErrorCode::NotFound,
    message: "pattern not found",
};
/// A channel selection named a channel that does not exist.
pub(crate) const NO_CHANNEL: Refusal = Refusal {
    code: ErrorCode::NotFound,
    message: "channel not found",
};
/// The piano roll was wanted but the project has no channel to show.
pub(crate) const NO_EDITOR: Refusal = Refusal {
    code: ErrorCode::NotFound,
    message: "no channel can show this pattern in the piano roll",
};
/// A save or open task ended without a result.
pub(crate) const TASK_DROPPED: Refusal = Refusal {
    code: ErrorCode::Internal,
    message: "the file operation was cancelled",
};
