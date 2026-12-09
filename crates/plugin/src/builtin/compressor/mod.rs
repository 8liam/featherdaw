//! A feed-forward compressor with soft knee and optional lookahead.

#[allow(clippy::module_inception)]
mod compressor;
mod config;

#[cfg(test)]
mod tests;

pub(super) use compressor::factory;
pub use config::COMPRESSOR_ID;
