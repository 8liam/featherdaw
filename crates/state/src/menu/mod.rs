//! The main menu spec. The native menu bar and the toolbar menu both build
//! from it, so their items and labels match.

mod config;
#[allow(clippy::module_inception)]
mod menu;
mod types;

pub use config::{CLEAR_RECENT, MAIN_MENU};
pub(crate) use config::{
    TAB_ABOUT, TAB_APPEARANCE, TAB_AUDIO, TAB_FILE, TAB_GENERAL, TAB_INFO, TAB_MIDI, TAB_PROJECT,
};
pub use types::*;
