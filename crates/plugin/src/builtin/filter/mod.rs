//! A state-variable filter with drive.

mod config;
#[allow(clippy::module_inception)]
mod filter;

#[cfg(test)]
mod tests;

pub use config::FILTER_ID;
pub(super) use filter::factory;
