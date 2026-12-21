//! A two-voice stereo chorus.

#[allow(clippy::module_inception)]
mod chorus;
mod config;
mod layout;

#[cfg(test)]
mod tests;

pub(super) use chorus::{factory, metered_factory};
pub use config::CHORUS_ID;
pub(super) use layout::layout;

/// Parameter ids other built-ins drive.
pub(super) mod ids {
    pub(in crate::builtin) use super::config::{DEPTH, MIX, RATE};
}
