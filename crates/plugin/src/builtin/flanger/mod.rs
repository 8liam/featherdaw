//! A flanger: a short modulated delay with feedback.

mod config;
#[allow(clippy::module_inception)]
mod flanger;
mod layout;

#[cfg(test)]
mod tests;

pub use config::FLANGER_ID;
pub(super) use flanger::{factory, metered_factory};
pub(super) use layout::layout;
