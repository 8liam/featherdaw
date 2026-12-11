//! A soft clipper with an adjustable knee and 2x or 4x oversampling.

mod layout;
pub(super) use layout::layout;
mod config;
#[allow(clippy::module_inception)]
mod soft_clipper;

#[cfg(test)]
mod tests;

pub use config::SOFT_CLIPPER_ID;
pub(super) use soft_clipper::factory;
