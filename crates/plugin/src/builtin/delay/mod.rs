//! A stereo feedback delay.

mod config;
#[allow(clippy::module_inception)]
mod delay;

#[cfg(test)]
mod tests;

pub use config::DELAY_ID;
pub(super) use delay::factory;
