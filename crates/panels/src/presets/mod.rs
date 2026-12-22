//! Loading and saving presets, and pointing the Sampler at a file. The editor
//! and the browser share these functions, and each one is a single undo step.

mod apply;
mod atlas;
mod config;
mod edit;
mod kits;
mod sample;
mod save;
#[cfg(test)]
mod tests;

pub(crate) use apply::{apply_to, open_in_project};
pub use atlas::load_atlas_layer;
pub(crate) use config::*;
pub(crate) use edit::{randomize, save_user, set_config};
pub(crate) use kits::{cut_loop, dump_slices, load_loop, load_pad, place_slice, set_markers};
pub use sample::{load_sample, load_wavetable};
pub(crate) use save::save_from;
