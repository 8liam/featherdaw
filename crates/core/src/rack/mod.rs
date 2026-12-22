//! Channel rack operations shared by the app and the control crate: step
//! detection, cloning, filling, loops, filter groups, free mixer routing and
//! timing.

mod groups;
mod looping;
mod ops;
mod steps;
mod swing;
mod transform;

#[cfg(test)]
mod tests;

pub use groups::{channel_groups, rename_channel_group};
pub use looping::{
    bar_beat_step, channel_loop, loop_starts, steps_per_bar, steps_per_signature_beat,
};
pub use ops::{
    FillEvery, channel_root_key, clone_channels, fill_steps, fill_steps_on, free_track_routes,
    pattern_steps,
};
pub use steps::{lane_key, melodic_lane, plain_lane, step_cell, step_index, step_shift};
pub use swing::{played_start, shifted_start, swung_start};
pub use transform::{StepTransform, channel_steps, transform_steps};
