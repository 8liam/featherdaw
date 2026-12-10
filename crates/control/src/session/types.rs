//! Session request types and the headless session.

use std::path::PathBuf;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_core::{PatternId, Project, Tick};
use studio_plugin::Registry;
use studio_project::History;

use crate::library::Library;
use crate::model::{BitDepthSpec, PlayModeSpec};

/// File, render and history requests. Handled by the headless session and
/// by the app.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum SessionCommand {
    /// Replace the open project with a new one from the default template.
    New {
        /// Project name.
        #[serde(default)]
        name: Option<String>,
    },
    /// Open a project file.
    Open {
        /// Absolute path to a .osp file.
        path: PathBuf,
    },
    /// Save the project.
    Save {
        /// Absolute path; omitted saves to the file it came from.
        #[serde(default)]
        path: Option<PathBuf>,
    },
    /// Render the song to a WAV file.
    Render {
        /// Absolute path of the WAV file to write.
        path: PathBuf,
        /// Frames per second; defaults to 48000.
        #[serde(default)]
        sample_rate: Option<u32>,
        /// Sample format; defaults to 16-bit.
        #[serde(default)]
        bit_depth: Option<BitDepthSpec>,
    },
    /// Undo the last step.
    Undo,
    /// Redo the last undone step.
    Redo,
}

/// Transport and selection requests. They change what the running app plays
/// or shows, not the saved song, so only the app handles them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub enum LiveCommand {
    /// Start playback.
    Play,
    /// Stop playback and return to the start.
    Stop,
    /// Choose pattern or song playback.
    SetPlayMode {
        /// Play mode.
        mode: PlayModeSpec,
    },
    /// Move the playhead.
    SetPosition {
        /// Position in ticks.
        #[schemars(with = "u64")]
        position: Tick,
    },
    /// Make a pattern the selected one in the channel rack and piano roll.
    SelectPattern {
        /// Pattern id.
        #[schemars(with = "u32")]
        pattern: PatternId,
    },
}

/// One open project with its file, undo history, processor registry and,
/// once a library request arrives, the scanned library. Handles every
/// request kind except live ones.
pub struct Session {
    pub(super) project: Project,
    pub(super) path: Option<PathBuf>,
    pub(super) history: History,
    pub(super) dirty: bool,
    pub(super) registry: Arc<Registry>,
    pub(super) library: Option<Library>,
}
