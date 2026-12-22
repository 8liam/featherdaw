//! Loop slicing for the beat slicer: sample-accurate transient positions and
//! equal or beat-long divisions of a decoded loop, syllables of a voice, and
//! the pitch and level of each part.

pub mod config;
mod detect;
mod segments;
mod syllables;
#[cfg(test)]
mod tests;
mod types;

pub use detect::{slice_buffer, slice_file, slice_points, transient_frames};
pub use segments::describe_segments;
pub use syllables::syllable_spans;
pub use types::{BeatTempo, OnsetSlicing, Segment, SliceMode, SlicePoints, SliceSpan};
