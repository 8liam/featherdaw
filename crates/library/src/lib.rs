//! Library folders: persistence, scanning, the index and search.

pub mod config;
mod error;
mod index;
pub mod packs;
mod persist;
pub mod presets;
mod scan;
mod search;
mod types;

pub use error::LibraryError;
pub use persist::{load_config, save_config};
pub use scan::scan_folder;
pub use types::*;
