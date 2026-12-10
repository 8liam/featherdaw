//! Tool errors. Each becomes an MCP tool result with `isError` set.

use std::path::PathBuf;

use studio_control::{ControlError, ErrorCode, WireError};

/// Why a tool call failed. The message is written for a language model.
#[derive(Debug, thiserror::Error)]
pub enum ToolError {
    /// The project layer or the app rejected the request.
    #[error("{}: {message}", code_name(*.code))]
    Control {
        /// Wire category.
        code: ErrorCode,
        /// Detail from the handler.
        message: String,
    },
    /// The arguments do not match the tool's schema.
    #[error("invalid arguments: {0}")]
    Arguments(String),
    /// A path breaks the server's path rules.
    #[error("invalid path {path}: {reason}")]
    Path {
        /// Path the client sent.
        path: PathBuf,
        /// Rule it breaks.
        reason: &'static str,
    },
    /// The app speaks another protocol version.
    #[error("{0}. Update openstudio or openstudio-mcp so both match.")]
    VersionMismatch(String),
    /// The app went away during a live session.
    #[error(
        "the connection to the openstudio app was lost. The server is now headless; \
         call open_project (or new_project) before editing again"
    )]
    Disconnected,
    /// The request reached the app but no reply came back.
    #[error(
        "the openstudio app stopped answering after the request was sent ({0}); it may have \
         been applied. Check project_snapshot or connection_status before retrying"
    )]
    Unanswered(std::io::Error),
    /// Headless after a lost live session, with no project opened yet.
    #[error(
        "no project is open since the app connection was lost; call open_project or new_project first"
    )]
    NeedsOpen,
    /// A headless write was refused because the app answers again.
    #[error("the openstudio app is running again; retry the call and it will go to the app")]
    AppRunning,
    /// The app sent something the server did not expect.
    #[error("unexpected reply from the app: {0}")]
    Unexpected(String),
    /// Audio analysis failed.
    #[error("analysis failed: {0}")]
    Analysis(#[from] studio_analysis::AnalysisError),
    /// A composing helper rejected its input.
    #[error("{0}")]
    Compose(#[from] studio_compose::ComposeError),
    /// The library folder list could not be read.
    #[error("library: {0}")]
    Library(#[from] studio_library::LibraryError),
    /// A socket or file operation failed.
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    /// A result could not be encoded.
    #[error("json: {0}")]
    Json(#[from] serde_json::Error),
}

impl From<ControlError> for ToolError {
    fn from(error: ControlError) -> Self {
        Self::Control {
            code: error.code(),
            message: error.to_string(),
        }
    }
}

impl From<WireError> for ToolError {
    fn from(error: WireError) -> Self {
        Self::Control {
            code: error.code,
            message: error.message,
        }
    }
}

/// The snake_case wire name of an error code.
pub fn code_name(code: ErrorCode) -> String {
    serde_json::to_value(code)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_else(|| format!("{code:?}"))
}
