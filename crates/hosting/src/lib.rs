//! Finds third-party plugins in every format and turns them into registry
//! factories.
//!
//! Loading a plugin runs its code, and a broken one can crash the process.
//! Scans therefore run in a child process (the app binary started with
//! `--scan-plugin`), one plugin file at a time, with a timeout. Results are
//! cached by file and modification time, so a normal start loads nothing.

mod cache;
mod catalog;
mod child;
pub mod config;
mod registry;
mod scan;

pub use catalog::{CatalogEntry, PluginCatalog};
pub use child::run_scan_child;
pub use registry::registry_with_plugins;
pub use scan::{ScanMode, scan};
