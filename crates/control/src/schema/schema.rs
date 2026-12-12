//! Schema generation.

use schemars::{Schema, schema_for};

use crate::command::Command;
use crate::protocol::Request;
use crate::view::Response;

/// Schema of one request line.
pub fn request_schema() -> Schema {
    schema_for!(Request)
}

/// Schema of one command.
pub fn command_schema() -> Schema {
    schema_for!(Command)
}

/// Schema of a successful response.
pub fn response_schema() -> Schema {
    schema_for!(Response)
}
