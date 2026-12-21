//! The channel rack and step sequencer.

pub mod actions;
mod channel_menu;
pub(crate) mod channel_row;
mod component;
mod config;
mod graph;
mod header;
mod settings;
pub(crate) mod step_grid;
mod types;
mod voice_settings;

pub use actions::key_bindings;
pub use header::ChannelRackHeader;
pub use settings::open_channel_settings;
pub use types::*;
