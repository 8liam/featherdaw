//! Headless session: one open project with its file, history and services.

mod config;
#[allow(clippy::module_inception)]
mod session;
mod specs;
mod types;

pub use session::export_midi;
pub use types::{ConsolidateSpec, LiveCommand, RenderSpec, Session, SessionCommand, StemSpec};

#[cfg(test)]
mod tests;
