//! The macOS menu bar.

mod config;
#[allow(clippy::module_inception)]
mod menus;
mod types;

pub(crate) use menus::{bar, install, refresh_toggles};
pub(crate) use types::*;
