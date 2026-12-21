//! Owner of the open project.

pub(crate) mod config;
pub(crate) mod store;
mod types;

pub use store::{
    ControlOutcome, FeedbackMemory, LinkFeedback, ScoreDumpError, accept_controller_learn,
    audio_length, automation_source, control_change, control_input, controller_feedback,
    create_automation_clip, dump_score_log, free_track, remove_controller_link, set_global_links,
    start_controller_learn, start_last_tweaked_learn, update_controller_learn,
};
pub use types::*;
