//! Saving the folder list.

pub(crate) mod lists;
pub(crate) mod store;

pub use lists::{load_lists, save_lists};
pub use store::{load_config, save_config};
