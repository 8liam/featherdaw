//! Pure helpers of the app.

mod args;
mod config;
mod fuzzy;
mod paths;
mod recent;
// Only the control socket saves the offset alone; Settings saves it with
// the other audio settings on every platform.
#[cfg(unix)]
mod record_offset;
mod star_prompt;
mod theme;
mod types;

pub(crate) use fuzzy::rank;
pub(crate) use paths::{next_version, with_extension};
pub(crate) use recent::{clear_recent_files, recent_entries};
#[cfg(unix)]
pub(crate) use record_offset::save_record_offset;
pub(crate) use star_prompt::claim_star_prompt;
pub(crate) use theme::save_theme;
pub(crate) use types::LaunchOptions;
