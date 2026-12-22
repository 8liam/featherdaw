//! Finds third-party plugins in every format and turns them into registry
//! factories.
//!
//! Loading a plugin runs its code, and a broken one can crash the process.
//! Scans therefore run in a child process (the app binary started with
//! `--scan-plugin`), one plugin file at a time, with a timeout. Results are
//! cached by file and modification time, so a normal start loads nothing.
//!
//! On Unix a plugin can also play in a helper process (`--sandbox-plugin`), so
//! its crash leaves the app and the song alone.

mod cache;
mod catalog;
mod child;
pub mod config;
mod registry;
#[cfg(unix)]
mod sandbox;
mod scan;

pub use catalog::{CatalogEntry, PluginCatalog};
pub use child::run_scan_child;
pub use registry::{Sandbox, registry_with_plugins, run_sandbox_helper};
/// For the sandbox benchmark, whose caller stands in for a device thread.
#[cfg(unix)]
#[doc(hidden)]
pub use sandbox::request_realtime;
#[cfg(unix)]
pub use sandbox::{ResolvePlugin, run_sandbox_helper_with};
pub use scan::{ScanMode, scan};
