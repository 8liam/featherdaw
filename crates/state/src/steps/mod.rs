//! Step sequencer lanes: which notes count as steps, and which editor a
//! pattern opens in.

mod editor;
mod lane;

#[cfg(test)]
mod tests;

pub use editor::{PatternEditTarget, PatternEditor, pattern_editor, pattern_editor_in};
pub use lane::{lane_key, melodic_lane, plain_lane, step_cell, step_index, step_shift};
