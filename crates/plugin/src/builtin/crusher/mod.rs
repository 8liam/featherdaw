//! A bit crusher and sample-rate reducer with fractional settings, dither
//! and clock jitter.

mod config;
mod layout;
pub(super) use layout::layout;
#[allow(clippy::module_inception)]
mod crusher;

#[cfg(test)]
mod tests;

pub use config::CRUSHER_ID;
pub(super) use crusher::{factory, metered_factory};
