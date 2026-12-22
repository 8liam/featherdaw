//! Every command of the app, read from the menu bar and the keymap, for the
//! command palette and the shortcuts sheet.

mod catalog;
mod config;
mod keys;
mod types;

pub(crate) use catalog::{commands, matching_shortcuts, shortcut_groups};
pub(crate) use types::CommandInfo;
