//! Pure helpers of the app.

mod args;
mod config;
mod fuzzy;
mod paths;
mod recent;
mod types;

pub(crate) use fuzzy::rank;
pub(crate) use paths::{next_version, with_extension};
pub(crate) use recent::{clear_recent_files, recent_entries};
pub(crate) use types::LaunchOptions;
