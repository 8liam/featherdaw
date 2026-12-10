//! JSON Schemas of the wire types, for MCP tool definitions.

#[allow(clippy::module_inception)]
mod schema;

pub use schema::{command_schema, request_schema, response_schema};
