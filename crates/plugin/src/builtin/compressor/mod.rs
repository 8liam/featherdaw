//! A feed-forward compressor with soft knee and optional lookahead.

mod layout;
pub(super) use layout::layout;
#[allow(clippy::module_inception)]
mod compressor;
mod config;

#[cfg(test)]
mod tests;

pub(super) use compressor::{factory, metered_factory};
pub use config::COMPRESSOR_ID;
