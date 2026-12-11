//! Undo history, the song compiler, project files and app settings.

mod compile;
pub mod config;
mod controller;
mod error;
mod history;
mod io;
pub mod midi;
mod presets;
mod processors;
mod settings;
mod types;

pub use compile::{automation_scale, compile_song, tempo_map};
pub use controller::{controller_edit, controller_plain, controller_position, links_for};
pub use error::ProjectError;
pub use io::{load_project, resolve_missing_samples, save_project};
pub use presets::*;
pub use processors::{ProcessorHost, ProcessorSlots, compile_offline, compile_offline_hosted};
pub use settings::{load_settings, save_settings};
pub use types::*;
