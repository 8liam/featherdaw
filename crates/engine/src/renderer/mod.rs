//! The block renderer that the audio callback drives.

#[allow(clippy::module_inception)]
pub(crate) mod renderer;
pub(crate) mod scheduler;
pub(crate) mod transport;

pub use renderer::Renderer;
