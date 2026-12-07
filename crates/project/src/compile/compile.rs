//! Turns a project into the snapshot the engine plays.

use studio_core::{Project, RenderSong, SamplePool};

/// Builds the render snapshot of a project.
pub fn compile_song(project: &Project, _pool: &SamplePool) -> RenderSong {
    // STUB(D): channels, patterns, clips, mixer order and song length.
    RenderSong {
        tempo: project.tempo,
        ..RenderSong::default()
    }
}
