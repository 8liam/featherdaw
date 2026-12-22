//! Link between the UI and the engine.

mod analysis;
pub(crate) mod bridge;
pub(crate) mod config;
mod launches;
mod types;

pub use launches::{learn_launch_key, press_launch_key, start_launch_learn};
pub use types::*;
