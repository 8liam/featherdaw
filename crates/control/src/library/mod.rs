//! The user's sample library: folders, search and browsing.

mod browse;
mod config;
#[allow(clippy::module_inception)]
mod library;
mod types;

pub use library::query_library;
pub use types::{Library, LibraryQuery};
