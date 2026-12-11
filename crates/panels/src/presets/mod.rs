//! Loading and saving presets, and pointing the Sampler at a file. The editor
//! and the browser share these functions, and each one is a single undo step.

mod apply;
mod atlas;
mod config;
mod kits;
mod sample;
mod save;
#[cfg(test)]
mod tests;

pub(crate) use apply::{apply_to, open_in_project};
pub use atlas::load_atlas_layer;
pub(crate) use config::*;
pub(crate) use kits::{dump_slices, load_loop, load_pad};
pub use sample::load_sample;
pub(crate) use save::save_from;
