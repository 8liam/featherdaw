//! The main window root.

mod autosave;
mod component;
mod config;
mod device_watch;
mod editor_recording;
mod export;
mod files;
mod flp_files;
mod layout;
mod live_input;
mod midi_files;
mod monitoring;
mod panels;
mod patterns;
mod plugin_panels;
mod plugin_place;
mod project_files;
mod recording;
mod settings;
mod star_prompt;
mod to_midi;
mod transport;
mod types;
mod typing;

#[cfg(test)]
mod tests;

pub(crate) use plugin_panels::select_channel_of;
pub(crate) use types::{Launch, Workspace};
