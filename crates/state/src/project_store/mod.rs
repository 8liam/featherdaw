//! Owner of the open project.

pub(crate) mod config;
pub(crate) mod store;
mod types;

pub use store::{
    ScoreDumpError, audio_length, automation_source, control_change, create_automation_clip,
    dump_score_log, free_track, start_controller_learn,
};
pub use types::*;
