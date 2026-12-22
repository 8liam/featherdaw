//! Channel rack operations shared by the app and the control crate: step
//! detection, cloning, filling, free mixer routing and swing.

mod ops;
mod steps;
mod swing;
mod transform;

#[cfg(test)]
mod tests;

pub use ops::{
    FillEvery, channel_root_key, clone_channels, fill_steps, fill_steps_on, free_track_routes,
    pattern_steps,
};
pub use steps::{lane_key, melodic_lane, plain_lane, step_cell, step_index, step_shift};
pub use swing::swung_start;
pub use transform::{StepTransform, channel_steps, transform_steps};
