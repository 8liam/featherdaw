//! Offline rendering of a project to audio files.

mod files;
mod isolate;
#[allow(clippy::module_inception)]
mod render;
mod resample;
mod types;

pub use files::{RenderFile, render_files};
pub use isolate::{SongRenderer, isolate_track};
pub use render::{
    check_plugins, check_stems, consolidate_options, decode_samples, extension_of, format_of_path,
    plan_consolidation, plan_pattern_bounce, plan_stems, render_consolidation, render_song_file,
    render_stems, render_wav, resolve_range, source_project, stem_options, stem_tracks,
};
pub use resample::plan_resample;
pub use types::{
    Bounce, Consolidation, RenderOptions, RenderSettings, Rendered, Resample, StemJob, StemSettings,
};
