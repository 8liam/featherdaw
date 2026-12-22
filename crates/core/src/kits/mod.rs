//! Edits for the sample kit instruments, shared by the app and the control
//! crate: point a Loop Slicer at a sliced loop, move its slice markers, set a
//! Drum Pads sample, dump a slicer's slices to the piano roll and write a
//! rhythm that plays them in another order.

mod chops;
mod ops;
#[cfg(test)]
mod tests;
mod types;

pub use chops::write_chops;
pub use ops::{dump_slices, load_pad_sample, load_slicer_loop, set_slice_starts};
pub use types::{ChopOrder, ChopPattern, ChopRoll, WrittenChops};
