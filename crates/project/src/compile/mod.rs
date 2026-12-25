//! Song compiler.

mod automation;
#[allow(clippy::module_inception)]
pub(crate) mod compile;
mod performance;
mod stretch_cache;

pub use automation::{automation_current, automation_position, automation_scale};
pub use compile::{compile_song, pending_stretches, tempo_map};
pub use stretch_cache::{PendingStretch, run_stretches};
