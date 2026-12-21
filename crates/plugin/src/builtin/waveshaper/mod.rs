//! A waveshaper: preset or drawn transfer curves with 2x or 4x oversampling.

mod config;
mod layout;
pub(super) use layout::layout;
#[allow(clippy::module_inception)]
mod waveshaper;

#[cfg(test)]
mod tests;

pub use config::WAVESHAPER_ID;
pub(super) use waveshaper::factory;
