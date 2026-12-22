//! Edits for the sample kit instruments, shared by the app and the control
//! crate: point a Loop Slicer at a sliced loop, move its slice markers, set a
//! Drum Pads sample and dump a slicer's slices to the piano roll.

mod ops;
#[cfg(test)]
mod tests;

pub use ops::{dump_slices, load_pad_sample, load_slicer_loop, set_slice_starts};
