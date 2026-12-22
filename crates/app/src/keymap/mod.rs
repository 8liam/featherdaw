//! Global key bindings.

mod config;
#[allow(clippy::module_inception)]
mod keymap;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) use config::PANIC;
pub(crate) use config::{PIANO_BASE_KEY, PIANO_KEYS, PIANO_VELOCITY};
pub(crate) use keymap::{Quit, key_bindings};
