//! VST3 plugin hosting through the `vst3` bindings (MIT or Apache-2.0,
//! generated from the MIT-licensed VST3 SDK headers).
//!
//! Every COM call is inside the private `ffi` module. The component,
//! processor and edit controller of one instance are shared by the
//! processor half and the controller half; the last half dropped deactivates
//! and terminates the plugin.

pub mod config;
mod factory;
#[allow(unsafe_code)]
mod ffi;
mod params;
mod scan;

pub use factory::Vst3Factory;
pub use scan::{find_plugins, scan_file, search_paths};
