//! Browser labels and dimensions.

use studio_ui::FlIcon;

use super::types::BrowserTab;

pub(super) const KEY_CONTEXT: &str = "Browser";
pub(super) const TITLE: &str = "Browser";
pub(super) const ADD_FOLDER: &str = "Add folder…";
pub(super) const PICK_FOLDERS: &str = "Add sample folders";
pub(super) const SEARCH: &str = "Search samples, presets and projects";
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
    (BrowserTab::All, FlIcon::Browser, "ALL"),
    (BrowserTab::Project, FlIcon::ProjectFile, "PROJECT"),
    (BrowserTab::Plugins, FlIcon::Plug, "PLUGINS"),
    (BrowserTab::Presets, FlIcon::Preset, "PRESETS"),
    (BrowserTab::Starred, FlIcon::Star, "STARRED"),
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

/// Panel title bar, as tall as the floating panel title bars.
pub(super) const TITLE_HEIGHT: f32 = 20.0;
pub(super) const TITLE_GAP: f32 = 2.0;
pub(super) const TAB_HEIGHT: f32 = 24.0;
pub(super) const TAB_GLYPH: f32 = 13.0;
pub(super) const TAB_CORNER: f32 = 2.0;
pub(super) const TAB_BORDER: f32 = 1.0;
pub(super) const ROW_GLYPH: f32 = 12.0;
/// Unstarred files show a faint star.
pub(super) const STAR_OFF_OPACITY: f32 = 0.3;
pub(super) const PADDING: f32 = 8.0;
pub(super) const INDENT: f32 = 12.0;
pub(super) const PREVIEW_HEIGHT: f32 = 42.0;
pub(super) const STAR_WIDTH: f32 = 16.0;

/// Waveforms of hovered files kept in memory.
pub(super) const HOVER_PEAKS_CACHED: usize = 32;
/// Hover time before a file is decoded for its waveform.
pub(super) const HOVER_DECODE_DELAY: std::time::Duration = std::time::Duration::from_millis(150);
