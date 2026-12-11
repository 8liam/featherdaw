//! Offline rendering of a project to audio files.

#[allow(clippy::module_inception)]
mod render;
mod types;

pub use render::{
    consolidate_options, extension_of, format_of_path, plan_consolidation, render_consolidation,
    render_song_file, render_stems, render_wav, resolve_range, stem_tracks,
};
pub use types::{Consolidation, RenderOptions, RenderSettings, StemSettings};
