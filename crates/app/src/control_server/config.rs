//! Control server constants.

use std::time::Duration;

use studio_control::ErrorCode;
use studio_core::PanelKind;

/// Environment variable that turns the control socket off when set to
/// `DISABLED_VALUE`.
pub(crate) const ENV_VAR: &str = "FEATHERDAW_CONTROL";
/// Value of `ENV_VAR` that disables the socket.
pub(crate) const DISABLED_VALUE: &str = "0";
/// Longest request line accepted, in bytes, without the newline.
pub(crate) const MAX_LINE_BYTES: usize = studio_control::protocol_config::MAX_LINE_BYTES;
/// Requests waiting for the main thread before clients block.
pub(crate) const JOB_QUEUE: usize = 64;
/// File name of the socket inside its private folder while its permissions
/// are set, before it is linked into place.
pub(crate) const TEMP_SOCKET_NAME: &str = "s";
/// Mode of that folder: only the user may enter it.
pub(crate) const PRIVATE_DIR_MODE: u32 = 0o700;
/// Panels in the order `describe_ui` lists the open ones.
pub(crate) const PANEL_ORDER: [PanelKind; 8] = [
    PanelKind::Playlist,
    PanelKind::ChannelRack,
    PanelKind::PianoRoll,
    PanelKind::Mixer,
    PanelKind::Browser,
    PanelKind::AudioEditor,
    PanelKind::Performance,
    PanelKind::PitchEditor,
];
/// The engine counts as running when the device asked for audio within
/// this long. Device callbacks come every few milliseconds and the bridge
/// polls every 50 ms at most when idle.
pub(crate) const ENGINE_RUNNING_WITHIN: Duration = Duration::from_secs(1);
/// Connections served at once. Further ones are closed at accept.
pub(crate) const MAX_CONNECTIONS: usize = 16;
/// How long a connection may sit without sending a line before it is
/// closed. Long, because an MCP server keeps its connection open between
/// tool calls; it reconnects when the next write fails.
pub(crate) const IDLE_TIMEOUT: Duration = Duration::from_secs(30 * 60);
/// How long writing one reply may block on a client that does not read.
/// A 16 MiB reply to a slow reader still fits well inside it.
pub(crate) const WRITE_TIMEOUT: Duration = Duration::from_secs(60);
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
/// Open would discard unsaved changes.
pub(crate) const UNSAVED: Refusal = Refusal {
    code: ErrorCode::Unavailable,
    message: "the open project has unsaved changes; save it first",
};
/// The piano roll was wanted but the project has no channel to show.
pub(crate) const NO_EDITOR: Refusal = Refusal {
    code: ErrorCode::NotFound,
    message: "no channel can show this pattern in the piano roll",
};
/// A launch while performance mode is off.
pub(crate) const PERFORMANCE_OFF: Refusal = Refusal {
    code: ErrorCode::InvalidArgument,
    message: "performance mode is off; turn it on with set_performance_mode",
};
/// A launch the engine did not take.
pub(crate) const NOT_LAUNCHED: Refusal = Refusal {
    code: ErrorCode::Unavailable,
    message: "the audio engine is not running or busy; nothing was launched",
};
/// Highest MIDI key `open_piano_roll` can center.
pub(crate) const MAX_MIDI_KEY: u8 = 127;
/// A key above the MIDI range.
pub(crate) const KEY_OUT_OF_RANGE: Refusal = Refusal {
    code: ErrorCode::InvalidArgument,
    message: "key must be 0 to 127",
};
/// A record filter with nothing to record.
pub(crate) const NOTHING_RECORDED: Refusal = Refusal {
    code: ErrorCode::InvalidArgument,
    message: "the record filter must keep notes, audio or automation on",
};
/// A count-in outside 1 to 4 bars.
pub(crate) const COUNT_IN_OUT_OF_RANGE: Refusal = Refusal {
    code: ErrorCode::InvalidArgument,
    message: "count_in_bars must be 1 to 4",
};
/// A latency offset beyond half a second either way.
pub(crate) const OFFSET_OUT_OF_RANGE: Refusal = Refusal {
    code: ErrorCode::InvalidArgument,
    message: "latency_offset_us must be -500000 to 500000",
};
/// A punch range without both ends, or ending at or before its start.
pub(crate) const EMPTY_PUNCH: Refusal = Refusal {
    code: ErrorCode::InvalidArgument,
    message: "punch range needs punch_start before punch_end",
};
/// The score log needs a channel that takes notes.
pub(crate) const NO_SCORE_CHANNEL: Refusal = Refusal {
    code: ErrorCode::InvalidArgument,
    message: "select a channel that is not an audio clip, then dump the score log again",
};
/// A save or open task ended without a result.
pub(crate) const TASK_DROPPED: Refusal = Refusal {
    code: ErrorCode::Internal,
    message: "the file operation was cancelled",
};
