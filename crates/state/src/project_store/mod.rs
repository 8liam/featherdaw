//! Owner of the open project.

pub(crate) mod config;
pub(crate) mod store;
mod types;

pub use store::{audio_length, automation_source, create_automation_clip, free_track};
pub use types::*;
