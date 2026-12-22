//! Audio analysis and chopping: measure a file, clip or channel sample, and
//! cut one into a Loop Slicer channel or turn it into notes. Decoding and
//! detection run in `analyze_audio`, `plan_chop` and `plan_audio_to_midi`,
//! which only read the project, so the app runs them off its main thread;
//! `ChopPlan::apply` and `AudioToMidiPlan::apply` make the edit.

mod analyze;
mod config;
mod cut;
mod plan;
mod source;
mod to_midi;
mod types;

pub use analyze::analyze_audio;
pub(crate) use cut::{Cut, cut_file, marker_frames};
pub use plan::{ChopPlan, plan_chop};
pub use to_midi::{AudioToMidiPlan, drum_channels, plan_audio_to_midi};
pub use types::*;
