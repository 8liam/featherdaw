//! Third-party plugins: the scan at startup, the registry swap, and the idle
//! pump that keeps plugin editors running and records their edits.

mod config;
mod idle;
mod launch;
#[allow(clippy::module_inception)]
mod plugins;
mod types;

pub(crate) use plugins::set_sandbox_default;
pub(crate) use types::PluginLibrary;
