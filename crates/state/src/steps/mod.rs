//! Step sequencer lanes: which notes count as steps, and which editor a
//! pattern opens in.

mod editor;
mod lane;

#[cfg(test)]
mod tests;

pub use editor::{PatternEditor, pattern_editor};
pub use lane::{lane_key, melodic_lane, plain_lane, step_index};
