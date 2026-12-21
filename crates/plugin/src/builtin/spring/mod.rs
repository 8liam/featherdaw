//! Spring: a spring tank of one to three springs. Each spring is a delay
//! loop through a long all-pass cascade, so every echo chirps: high
//! frequencies arrive first and the lows drip in after them.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod spring;

#[cfg(test)]
mod tests;

pub use config::SPRING_ID;
pub(super) use layout::layout;
pub(super) use spring::factory;
