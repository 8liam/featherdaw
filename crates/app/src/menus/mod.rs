//! The macOS menu bar.

mod config;
#[allow(clippy::module_inception)]
mod menus;

pub(crate) use menus::install;
