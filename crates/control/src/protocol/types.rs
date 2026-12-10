//! Request and response envelopes.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::catalog::CatalogQuery;
use crate::command::Command;
use crate::library::LibraryQuery;
use crate::query::Query;
use crate::session::{LiveCommand, SessionCommand};
use crate::view::Response;

/// Client-chosen id that pairs a response with its request.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(transparent)]
pub struct RequestId(pub u64);

/// One request line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Request {
    /// Echoed in the response.
    pub id: RequestId,
    /// What to do.
    pub payload: RequestPayload,
}

/// What a request asks for. Each kind is handled by one function, so every
/// handler covers all of its variants.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RequestPayload {
    /// Handshake; send first on a new connection.
    Hello {
        /// Protocol version the client speaks.
        protocol_version: u32,
    },
    /// Session state: file, unsaved changes, undo depth.
    Status,
    /// One project mutation, one undo step.
    Command(Command),
    /// Several mutations applied in order as one undo step; all or nothing.
    Batch {
        /// Undo label; defaults to "Control batch".
        #[serde(default)]
        label: Option<String>,
        /// Commands in order.
        commands: Vec<Command>,
    },
    /// A read of the open project.
    Query(Query),
    /// A read of the processor registry.
    Catalog(CatalogQuery),
    /// A read of the user's sample library.
    Library(LibraryQuery),
    /// New, open, save, render, undo, redo.
    Session(SessionCommand),
    /// Transport and selection; needs the running app.
    Live(LiveCommand),
}

/// One response line.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ResponseEnvelope {
    /// Id of the request this answers.
    pub id: RequestId,
    /// Result.
    pub result: Outcome,
}

/// Success or failure of a request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    /// The request succeeded.
    Ok(Box<Response>),
    /// The request failed and changed nothing.
    Error(WireError),
}

/// A failure as sent over the wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct WireError {
    /// Machine-readable category.
    pub code: ErrorCode,
    /// Human-readable detail.
    pub message: String,
}

/// Category of a failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ErrorCode {
    /// An id, processor or parameter does not exist.
    NotFound,
    /// A value is out of range or a request is malformed for its target.
    InvalidArgument,
    /// The request needs the running app.
    LiveOnly,
    /// A file could not be read or written.
    Io,
    /// The project file is damaged or from a newer version.
    InvalidProject,
    /// The line is not a valid request, or the versions differ.
    Protocol,
    /// The config directory or another resource is unavailable.
    Unavailable,
    /// Rendering or another internal step failed.
    Internal,
}
