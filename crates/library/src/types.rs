//! Public library types.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;

use crate::index::index::Child;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Identifies a library folder.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
pub struct LibraryFolderId(pub u32);

/// A folder the user added.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryFolder {
    /// Stable id.
    pub id: LibraryFolderId,
    /// Location on disk.
    pub path: PathBuf,
    /// Name shown in the browser.
    pub display_name: String,
}

/// The persisted folder list.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibraryConfig {
    /// Folders in browser order.
    pub folders: Vec<LibraryFolder>,
}

/// Identifies an entry in the index.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EntryId(pub u32);

/// A folder or audio file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryEntry {
    /// Id within the index.
    pub id: EntryId,
    /// Containing folder.
    pub parent: Option<EntryId>,
    /// File or folder name.
    pub name: String,
    /// Folder or audio.
    pub kind: EntryKind,
    /// Location on disk.
    pub path: PathBuf,
}

/// What an entry is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A folder.
    Folder,
    /// A playable file.
    Audio(AudioFormat),
    /// A `.ospreset` file.
    Preset,
    /// A `.osp` project file, or an FL Studio `.flp` one.
    Project,
}

impl EntryKind {
    /// Whether the entry is a file rather than a folder.
    pub fn is_file(self) -> bool {
        self != Self::Folder
    }
}

/// Recognized audio file types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioFormat {
    /// WAV.
    Wav,
    /// AIFF.
    Aiff,
    /// FLAC.
    Flac,
    /// MP3.
    Mp3,
    /// Ogg Vorbis.
    Ogg,
}

/// Entries found since the previous batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScanBatch {
    /// Folder being scanned.
    pub folder: LibraryFolderId,
    /// New entries in parent-first order, using ids local to this scan.
    pub entries: Vec<LibraryEntry>,
}

/// Totals of a finished scan.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanSummary {
    /// Folders found.
    pub folders: usize,
    /// Audio files found.
    pub files: usize,
    /// Entries that could not be read.
    pub errors: usize,
}

/// Folders open in the tree.
pub type ExpandedSet = HashSet<EntryId>;

/// Text typed into the browser search field. Matching ignores case, and
/// every word must appear in the file name or in a folder of its path.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchQuery {
    /// Raw query text.
    pub text: String,
}

/// One row of the flattened tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VisibleRow {
    /// Entry shown.
    pub entry: EntryId,
    /// Indentation level.
    pub depth: u16,
    /// Whether a folder row is open.
    pub expanded: bool,
}

/// Every scanned entry.
#[derive(Debug, Clone, Default)]
pub struct LibraryIndex {
    pub(crate) entries: Vec<LibraryEntry>,
    pub(crate) scan_ids: HashMap<LibraryFolderId, HashMap<EntryId, EntryId>>,
    pub(crate) roots: Vec<EntryId>,
    pub(crate) root_folders: HashMap<EntryId, LibraryFolderId>,
    pub(crate) children: HashMap<EntryId, BTreeSet<Child>>,
    pub(crate) files: Vec<SearchEntry>,
    pub(crate) folder_keys: HashMap<EntryId, Arc<str>>,
    pub(crate) paths: HashMap<PathBuf, EntryId>,
    pub(crate) folder_paths: HashMap<PathBuf, EntryId>,
}

/// A file as the search sees it: lowercase name and lowercase path from its root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SearchEntry {
    pub(crate) id: EntryId,
    pub(crate) name: Arc<str>,
    pub(crate) path: Arc<str>,
}

/// Starred and recently used files, persisted in the config directory.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BrowserLists {
    /// Starred files in the order they were added.
    pub favorites: Vec<PathBuf>,
    /// Recently used files, newest first.
    pub recent: Vec<PathBuf>,
}
