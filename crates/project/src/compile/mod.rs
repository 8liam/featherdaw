//! Song compiler.

mod automation;
#[allow(clippy::module_inception)]
pub(crate) mod compile;
mod stretch_cache;

pub use automation::{automation_position, automation_scale};
pub use compile::{compile_song, tempo_map};
