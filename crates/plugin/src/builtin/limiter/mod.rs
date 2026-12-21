//! A lookahead peak limiter with true-peak style detection.

mod config;
mod layout;
pub(super) use layout::layout;
#[allow(clippy::module_inception)]
mod limiter;

#[cfg(test)]
mod tests;

pub use config::LIMITER_ID;
pub(super) use limiter::factory;
