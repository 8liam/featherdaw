//! CLAP plugin hosting: finds `.clap` files, lists their plugins and wraps
//! each plugin class in a `ProcessorFactory`.
//!
//! An instance is split the same way as the processor API: the
//! `PluginInstance` and every main-thread call live in the controller, the
//! activated audio processor lives in the processor. Whichever half is dropped
//! last deactivates and destroys the plugin, so neither half can leak it.

pub mod config;
mod controller;
mod factory;
#[allow(unsafe_code)]
mod ffi;
mod host;
mod notes;
mod params;
mod processor;
mod scan;
mod shared;

pub use factory::ClapFactory;
pub use scan::{find_plugins, scan_file, search_paths};
