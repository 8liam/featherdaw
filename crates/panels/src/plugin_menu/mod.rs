//! Processor pickers: built-ins, then plugins by format and vendor.

mod config;
#[allow(clippy::module_inception)]
mod plugin_menu;

pub(crate) use plugin_menu::{OnPick, add_processors, group, missing_name};
