//! A phaser: swept all-pass stages with feedback.

mod config;
mod layout;
#[allow(clippy::module_inception)]
mod phaser;

#[cfg(test)]
mod tests;

pub use config::PHASER_ID;
pub(super) use layout::layout;
pub(super) use phaser::{factory, metered_factory};
