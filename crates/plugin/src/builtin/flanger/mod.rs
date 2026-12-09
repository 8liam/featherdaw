//! A flanger: a short modulated delay with feedback.

mod config;
#[allow(clippy::module_inception)]
mod flanger;

#[cfg(test)]
mod tests;

pub use config::FLANGER_ID;
pub(super) use flanger::factory;
