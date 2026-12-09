//! A two-voice stereo chorus.

#[allow(clippy::module_inception)]
mod chorus;
mod config;

#[cfg(test)]
mod tests;

pub(super) use chorus::factory;
pub use config::CHORUS_ID;
