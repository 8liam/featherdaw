//! Browser labels and dimensions.

pub(super) const KEY_CONTEXT: &str = "Browser";
pub(super) const TITLE: &str = "Browser";
pub(super) const ADD_FOLDER: &str = "Add folder";
pub(super) const PICK_FOLDERS: &str = "Add sample folders";
pub(super) const SEARCH: &str = "Search samples, presets and projects";
pub(super) const EMPTY: &str = "Add a sample folder or drop it here.";
pub(super) const NO_MATCHES: &str = "No matching files";
pub(super) const NO_CHANNEL: &str = "Select a channel before replacing its sample.";
pub(super) const REMOVE: &str = "Remove from browser";
pub(super) const RESCAN: &str = "Rescan";
pub(super) const OPEN: &str = "▾";
pub(super) const CLOSED: &str = "▸";
pub(super) const AUDIO: &str = "♪";
pub(super) const PRESET: &str = "◆";
pub(super) const PROJECT: &str = "▣";
pub(super) const STAR_ON: &str = "★";
pub(super) const STAR_OFF: &str = "☆";
pub(super) const FAVORITES: &str = "Favorites";
pub(super) const RECENT: &str = "Recent";
pub(super) const ADD_FAVORITE: &str = "Add to favorites";
pub(super) const REMOVE_FAVORITE: &str = "Remove from favorites";
pub(super) const PROJECT_HINT: &str = "Double-click a project or press Enter to open it.";

pub(super) const PADDING: f32 = 8.0;
pub(super) const INDENT: f32 = 12.0;
pub(super) const PREVIEW_HEIGHT: f32 = 42.0;
pub(super) const STAR_WIDTH: f32 = 16.0;

/// Waveforms of hovered files kept in memory.
pub(super) const HOVER_PEAKS_CACHED: usize = 32;
/// Hover time before a file is decoded for its waveform.
pub(super) const HOVER_DECODE_DELAY: std::time::Duration = std::time::Duration::from_millis(150);
