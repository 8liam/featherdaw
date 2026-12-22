//! Audio analysis and chopping: measure a file, clip or channel sample, and
//! cut one into a Loop Slicer channel. Decoding and detection run in
//! `analyze_audio` and `plan_chop`, which only read the project, so the app
//! runs them off its main thread; `ChopPlan::apply` makes the edit.

mod analyze;
mod config;
mod cut;
mod plan;
mod source;
mod types;

pub use analyze::analyze_audio;
pub(crate) use cut::{Cut, cut_file, marker_frames};
pub use plan::{ChopPlan, plan_chop};
pub use types::*;
