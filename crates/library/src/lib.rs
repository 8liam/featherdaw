//! Library folders: persistence, scanning, the index and search.

pub mod config;
mod error;
mod history;
mod index;
pub mod packs;
mod persist;
pub mod presets;
mod scan;
mod search;
mod types;

pub use error::LibraryError;
pub use history::BrowseHistory;
pub use persist::{load_config, load_lists, save_config, save_lists};
pub use scan::scan_folder;
pub use types::*;
