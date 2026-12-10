//! Offline WAV rendering of a project.

#[allow(clippy::module_inception)]
mod render;
mod types;

pub use render::render_wav;
pub use types::RenderSettings;
