//! Loop slicing for the beat slicer: sample-accurate transient positions and
//! equal or beat-long divisions of a decoded loop.

pub mod config;
mod detect;
#[cfg(test)]
mod tests;
mod types;

pub use detect::{slice_buffer, slice_file, slice_points, transient_frames};
pub use types::{BeatTempo, OnsetSlicing, SliceMode, SlicePoints};
