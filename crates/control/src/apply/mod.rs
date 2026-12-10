//! Turns commands into model edits and applies them.

#[allow(clippy::module_inception)]
mod apply;
mod automation;
mod channels;
mod config;
mod mixer;
mod notes;
mod patterns;
mod playlist;
mod samples;
mod song;
mod types;
mod validate;

pub use apply::{apply, apply_batch, apply_recorded, plan};
pub(crate) use samples::check_sample_path;
pub use types::{Applied, Planned, UndoStep};

#[cfg(test)]
mod tests;
