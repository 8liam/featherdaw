//! A phaser: swept all-pass stages with feedback.

mod config;
#[allow(clippy::module_inception)]
mod phaser;

#[cfg(test)]
mod tests;

pub use config::PHASER_ID;
pub(super) use phaser::factory;
