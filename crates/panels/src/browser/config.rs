//! Browser labels and dimensions.

use studio_ui::FlIcon;

use super::types::BrowserTab;

pub(super) const KEY_CONTEXT: &str = "Browser";
pub(super) const TITLE: &str = "Browser";
pub(super) const ADD_FOLDER: &str = "Add folder…";
pub(super) const PICK_FOLDERS: &str = "Add sample folders";
pub(super) const SEARCH: &str = "Search the browser";
pub(super) const EMPTY: &str = "Add a sample folder or drop it here.";
pub(super) const NO_MATCHES: &str = "No matching files";
pub(super) const NO_CHANNEL: &str = "Select a channel before replacing its sample.";
pub(super) const REMOVE: &str = "Remove from browser";
pub(super) const RESCAN: &str = "Rescan";
pub(super) const MENU_HINT: &str = "Browser options";
pub(super) const COLLAPSE_HINT: &str = "Collapse all folders";
pub(super) const REFRESH_HINT: &str = "Rescan folders";
pub(super) const COLLAPSE_ALL: &str = "Collapse all";
pub(super) const PLUGIN_HINT: &str = "Add plugins with + in the channel rack or a mixer slot.";
pub(super) const NO_PLUGINS: &str = "No plugins found";
pub(super) const NO_PROJECT_FILES: &str = "The project uses no files from the browser folders.";
pub(super) const NO_PRESETS: &str = "No presets in the browser folders";
pub(super) const NO_STARRED: &str = "Star a file to list it here.";
pub(super) const INSTRUMENTS: &str = "Instruments";
pub(super) const EFFECTS: &str = "Effects";
pub(super) const FAVORITES: &str = "Favorites";
pub(super) const RECENT: &str = "Recent";
pub(super) const ADD_FAVORITE: &str = "Add to favorites";
pub(super) const REMOVE_FAVORITE: &str = "Remove from favorites";
pub(super) const SEND_TO_CHANNEL: &str = "Send to selected channel";
pub(super) const OPEN_PRESET: &str = "Open preset";
pub(super) const OPEN_PROJECT: &str = "Open project";
pub(super) const REVEAL: &str = "Show in file manager";
pub(super) const PROJECT_HINT: &str = "Double-click a project or press Enter to open it.";

/// Tabs in FL order: tab, glyph and label.
pub(super) const TABS: [(BrowserTab, FlIcon, &str); 5] = [
    (BrowserTab::All, FlIcon::Browser, "All"),
    (BrowserTab::Project, FlIcon::ProjectFile, "Project"),
    (BrowserTab::Plugins, FlIcon::Plug, "Plugins"),
    (BrowserTab::Presets, FlIcon::Preset, "Presets"),
    (BrowserTab::Starred, FlIcon::Star, "Starred"),
];
/// Carets before folder glyphs.
pub(super) const OPEN: FlIcon = FlIcon::TreeExpanded;
pub(super) const CLOSED: FlIcon = FlIcon::TreeCollapsed;
pub(super) const FOLDER_GLYPH: FlIcon = FlIcon::Folder;
pub(super) const OPEN_FOLDER_GLYPH: FlIcon = FlIcon::FolderOpen;
pub(super) const AUDIO_GLYPH: FlIcon = FlIcon::Sample;
pub(super) const PRESET_GLYPH: FlIcon = FlIcon::Preset;
pub(super) const PROJECT_GLYPH: FlIcon = FlIcon::ProjectFile;
pub(super) const PLUGIN_GLYPH: FlIcon = FlIcon::Plug;
pub(super) const STAR_GLYPH: FlIcon = FlIcon::Star;

/// Browser caption and library controls.
pub(super) const TITLE_HEIGHT: f32 = 34.0;
pub(super) const TITLE_GAP: f32 = 2.0;
pub(super) const TAB_HEIGHT: f32 = 30.0;
pub(super) const TAB_GLYPH: f32 = 16.0;
pub(super) const ROW_HEIGHT: f32 = 28.0;
pub(super) const ROW_GAP: f32 = 7.0;
pub(super) const ROW_GLYPH: f32 = 15.0;
/// Unstarred files show a faint star.
pub(super) const STAR_OFF_OPACITY: f32 = 0.6;
pub(super) const PADDING: f32 = 8.0;
pub(super) const INDENT: f32 = 14.0;
pub(super) const PREVIEW_HEIGHT: f32 = 54.0;
pub(super) const STAR_WIDTH: f32 = 22.0;

/// Waveforms of hovered files kept in memory.
pub(super) const HOVER_PEAKS_CACHED: usize = 32;
/// Hover time before a file is decoded for its waveform.
pub(super) const HOVER_DECODE_DELAY: std::time::Duration = std::time::Duration::from_millis(150);
