//! Helper types.

use std::path::PathBuf;

/// What the command line asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct LaunchOptions {
    /// Project to open at startup.
    pub project: Option<PathBuf>,
    /// Start playback once the project is loaded.
    pub play: bool,
    /// Start in song mode.
    pub song: bool,
    /// Show the frame time overlay and log its numbers.
    pub debug_overlay: bool,
}
