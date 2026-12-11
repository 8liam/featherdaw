//! MCP server that lets an AI client build songs in openstudio: import sounds
//! from the local library, compose from music theory helpers, arrange, mix and
//! render, against the running app (live) or a project file (headless).

pub mod backend;
pub mod cli;
pub mod config;
pub mod error;
pub mod extension;
pub mod paths;
pub mod server;
pub mod tools;

pub use server::OpenStudioServer;
