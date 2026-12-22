//! Tool errors. Each becomes an MCP tool result with `isError` set.

use std::path::PathBuf;

use studio_control::{ControlError, ErrorCode, WireError};
use studio_mixassist::MixError;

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
    Schema(String),
    /// The arguments fit the schema but name something that does not work.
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
    #[error("{0}. Update FeatherDAW or featherdaw-mcp so both match.")]
    VersionMismatch(String),
    /// The app went away during a live session.
    #[error(
        "the connection to the FeatherDAW app was lost. The server is now headless; \
         call open_project (or new_project) before editing again"
    )]
    Disconnected,
    /// The request reached the app but no reply came back.
    #[error(
        "the FeatherDAW app stopped answering after the request was sent ({0}); it may have \
         been applied. Check project_snapshot or connection_status before retrying"
    )]
    Unanswered(std::io::Error),
    /// Headless after a lost live session, with no project opened yet.
    #[error(
        "no project is open since the app connection was lost; call open_project or new_project first"
    )]
    NeedsOpen,
    /// A headless write was refused because the app answers again.
    #[error("the FeatherDAW app is running again; retry the call and it will go to the app")]
    AppRunning,
    /// A headless edit, save or render was refused because the app started
    /// meanwhile. The headless project stays in memory.
    #[error(
        "the FeatherDAW app is running; headless work kept, not saved. This server stays \
         headless so a save never writes the app's project over your file. Quit the app and \
         retry to continue (save_project then saves the headless project)"
    )]
    AppRunningHeadlessKept,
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
    /// The mix assistant or set builder rejected the request.
    #[error("mix assistant: {0}")]
    Mix(String),
    /// A project file could not be read.
    #[error("project file: {0}")]
    Project(#[from] studio_project::ProjectError),
    /// A live tool needs the app's project as saved, but it has unsaved changes or no file.
    #[error(
        "this tool plans against the project file in live mode, and the app's project {0}. \
         Save it (save_project with a path) and retry"
    )]
    LiveUnsaved(&'static str),
    /// The project file names samples that are missing on disk.
    #[error(
        "{0} sample(s) of the project file are missing on disk, so measurements would be wrong; \
         relink them in the app first"
    )]
    MissingSamples(usize),
    /// A plan stage returned other results than planned, so later ids would be wrong.
    #[error(
        "stage {0:?} gave other results than planned, so the project differs from the one the \
         plan was made for. The applied stages were undone; run the planner again"
    )]
    PlanDrift(String),
    /// Rolling back a plan met an undo step that was not one of its stages.
    #[error(
        "rolling back the plan stopped at stage {stage:?}: the last undo step was {found:?}, \
         not this stage, so it was left in place. Check project_snapshot and undo by hand"
    )]
    RollbackStopped {
        /// Stage the rollback expected to undo.
        stage: String,
        /// Label of the undo step found instead.
        found: Option<String>,
    },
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

impl From<MixError> for ToolError {
    fn from(error: MixError) -> Self {
        match error {
            MixError::Control(control) => control.into(),
            other => Self::Mix(other.to_string()),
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
