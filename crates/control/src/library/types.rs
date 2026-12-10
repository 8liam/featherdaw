//! Library query and catalog types.

use std::path::PathBuf;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use studio_library::{LibraryConfig, LibraryIndex};

/// One read of the user's local sample library.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "query", rename_all = "snake_case", deny_unknown_fields)]
pub enum LibraryQuery {
    /// Library folders the user added.
    Folders,
    /// Files whose name or folder path contains every word of `text`.
    Search {
        /// Words to match, case-insensitive.
        text: String,
        /// Most results; defaults to 200.
        #[serde(default)]
        limit: Option<usize>,
    },
    /// Subfolders and audio files of a folder inside the library.
    Browse {
        /// Absolute folder path inside a library folder.
        path: PathBuf,
    },
    /// Format, channels, sample rate and duration of an audio file.
    SampleInfo {
        /// Absolute path to the audio file.
        path: PathBuf,
    },
}

/// Library folders and their scanned index.
#[derive(Debug, Clone, Default)]
pub struct Library {
    /// Folders in browser order.
    pub config: LibraryConfig,
    /// Every scanned entry.
    pub index: LibraryIndex,
}
