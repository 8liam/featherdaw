//! Loop slicing for the beat slicer: sample-accurate transient positions and
//! equal grid divisions of a decoded loop.

pub mod config;
mod slices;
#[cfg(test)]
mod tests;
mod types;

pub use slices::{slice_buffer, slice_file, slice_points, transient_frames};
pub use types::{SliceMode, SlicePoints};
