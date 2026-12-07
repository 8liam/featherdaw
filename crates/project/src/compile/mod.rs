//! Song compiler.

#[allow(clippy::module_inception)]
pub(crate) mod compile;

pub use compile::compile_song;
