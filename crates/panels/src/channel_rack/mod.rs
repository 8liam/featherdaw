//! The channel rack and step sequencer.

pub mod actions;
pub(crate) mod channel_row;
mod component;
mod config;
mod header;
pub(crate) mod step_grid;
mod types;

pub use actions::key_bindings;
pub use header::ChannelRackHeader;
pub use types::*;
