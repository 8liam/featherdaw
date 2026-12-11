//! A seven-band parametric equaliser.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod eq;

#[cfg(test)]
mod tests;

pub use config::EQ_ID;
pub(super) use eq::factory;
