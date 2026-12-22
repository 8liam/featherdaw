//! Turns commands into model edits and applies them.

#[allow(clippy::module_inception)]
mod apply;
mod automation;
mod channels;
mod config;
mod controllers;
mod kits;
mod midi;
mod mixer;
mod note_tools;
mod notes;
mod patterns;
mod playlist;
mod presets;
mod rack;
mod sampler;
mod samples;
mod song;
mod types;
mod validate;

pub(crate) use apply::apply_edit;
pub use apply::{
    apply, apply_batch, apply_batch_probed, apply_probed, apply_recorded, hosted_plugin, plan,
};
pub(crate) use automation::current_points;
pub(crate) use mixer::impulse_config;
pub(crate) use note_tools::scale_kind;
pub(crate) use sampler::owner_config;
pub(crate) use samples::check_patch_path;
pub use samples::check_sample_path;
pub use samples::probe_audio_clips;
pub use types::{Applied, AudioProbes, Planned, UndoStep};

#[cfg(test)]
mod tests;
