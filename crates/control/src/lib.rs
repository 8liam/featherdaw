//! Typed commands and queries that edit FeatherDAW projects, shared by the
//! MCP server (headless) and the running app (live, over a local socket).

mod apply;
mod catalog;
mod chop;
mod command;
pub mod config;
mod error;
mod hints;
mod library;
mod model;
mod protocol;
mod query;
mod render;
mod schema;
mod session;
#[cfg(test)]
mod test_support;
mod view;

pub use apply::{
    Applied, AudioProbes, Planned, UndoStep, apply, apply_batch, apply_batch_probed, apply_probed,
    apply_recorded, check_sample_path, hosted_plugin, pending_resynthesis, plan, probe_audio_clips,
};
pub use catalog::{CatalogQuery, check_processors, fill_current_points, query_catalog};
pub use chop::*;
pub use command::*;
pub use error::{ControlError, Invalid};
pub use hints::explain;
pub use library::{Library, LibraryQuery, query_library};
pub use model::*;
pub use protocol::config as protocol_config;
pub use protocol::*;
pub use query::{Query, query};
pub use render::*;
pub use schema::{command_schema, request_schema, response_schema};
pub use session::{
    AudioEdit, AudioEditJob, AudioEditOpSpec, AudioEditSpec, AudioPlaceSpec, BouncePatternSpec,
    ConsolidateSpec, FrameRangeSpec, IsolatePartSpec, LiveCommand, PitchEditSpec, PitchJob, PitchOpSpec, PitchResult, PitchSpec, RenderSpec, ResampleModeSpec,
    ResampleSourceSpec, ResampleSpec, Session, SessionCommand, StemSpec, amplitude_db,
    edit_audio_file, edit_preset, effect_meters_readout, export_midi, export_package, import_flp,
    list_templates, new_project, save_template, save_user_preset, template_project, unpack_package,
    visualizer_readout,
};
pub use view::*;
