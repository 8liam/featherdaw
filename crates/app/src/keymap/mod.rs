//! Global key bindings.

mod config;
#[allow(clippy::module_inception)]
mod keymap;

pub(crate) use config::{PIANO_BASE_KEY, PIANO_KEYS, PIANO_VELOCITY};
pub(crate) use keymap::{Quit, key_bindings};
