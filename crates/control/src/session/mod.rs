//! Headless session: one open project with its file, history and services.

mod config;
#[allow(clippy::module_inception)]
mod session;
mod types;

pub use session::export_midi;
pub use types::{LiveCommand, Session, SessionCommand};

#[cfg(test)]
mod tests;
