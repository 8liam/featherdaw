//! Global key bindings.

mod config;
#[allow(clippy::module_inception)]
mod keymap;

pub(crate) use keymap::{Quit, key_bindings};
