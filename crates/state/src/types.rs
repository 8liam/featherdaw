//! Events, modes and drag payloads shared across the UI.

use std::path::PathBuf;

use gpui::SharedString;
use studio_core::{PanelKind, PatternId};
use studio_engine::StreamFault;

use crate::menu;

/// Emitted by `ProjectStore`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectEvent {
    /// The project was edited.
    Changed(ChangeScope),
    /// A different project was loaded.
    Loaded,
    /// The project was written to disk.
    Saved,
}

/// Which part of the project an edit touched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeScope {
    /// Channel list or channel settings.
    Channels,
    /// Notes of one pattern.
    Pattern(PatternId),
    /// Pattern list or pattern settings.
    Patterns,
    /// Playlist tracks or clips.
    Playlist,
    /// Mixer settings.
    Mixer,
    /// Tempo or time signature.
    Tempo,
    /// Sample pool.
    Samples,
    /// Author, title, genre and notes. Nothing plays differently.
    Info,
    /// Several areas, or one without its own scope.
    All,
}

/// Emitted by `EngineBridge`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    /// The playhead position changed.
    PlayheadMoved,
    /// Play state or mode changed.
    TransportChanged,
    /// Meter values changed.
    MetersUpdated,
    /// The output stream failed and has to be replaced.
    DeviceFault(StreamFault),
    /// The system moved the output stream to another device.
    DeviceRerouted,
    /// A sandboxed plugin crashed or came back.
    CrashesChanged,
}

/// The editing tool of the playlist and piano roll.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum EditTool {
    /// Add one item.
    #[default]
    Draw,
    /// Add items along a drag.
    Paint,
    /// Remove items.
    Delete,
    /// Select items.
    Select,
    /// Cut items.
    Slice,
    /// Mute items.
    Mute,
    /// Zoom to an area.
    Zoom,
    /// Slide clip content inside a fixed start and end. The piano roll
    /// treats it as Draw.
    Slip,
}

/// Which panels are open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PanelVisibility {
    /// Playlist shown.
    pub playlist: bool,
    /// Channel rack shown.
    pub channel_rack: bool,
    /// Piano roll shown.
    pub piano_roll: bool,
    /// Mixer shown.
    pub mixer: bool,
    /// Browser shown.
    pub browser: bool,
    /// Audio editor shown.
    pub audio_editor: bool,
    /// Launch grid shown.
    pub performance: bool,
    /// Pitch editor shown.
    pub pitch_editor: bool,
}

impl PanelVisibility {
    /// Whether a panel is open.
    pub fn is_visible(&self, kind: PanelKind) -> bool {
        match kind {
            PanelKind::Playlist => self.playlist,
            PanelKind::ChannelRack => self.channel_rack,
            PanelKind::PianoRoll => self.piano_roll,
            PanelKind::Mixer => self.mixer,
            PanelKind::Browser => self.browser,
            PanelKind::AudioEditor => self.audio_editor,
            PanelKind::Performance => self.performance,
            PanelKind::PitchEditor => self.pitch_editor,
        }
    }

    /// Opens or closes a panel.
    pub fn set_visible(&mut self, kind: PanelKind, visible: bool) {
        let flag = match kind {
            PanelKind::Playlist => &mut self.playlist,
            PanelKind::ChannelRack => &mut self.channel_rack,
            PanelKind::PianoRoll => &mut self.piano_roll,
            PanelKind::Mixer => &mut self.mixer,
            PanelKind::Browser => &mut self.browser,
            PanelKind::AudioEditor => &mut self.audio_editor,
            PanelKind::Performance => &mut self.performance,
            PanelKind::PitchEditor => &mut self.pitch_editor,
        };
        *flag = visible;
    }
}

impl Default for PanelVisibility {
    fn default() -> Self {
        Self {
            playlist: true,
            channel_rack: true,
            piano_roll: false,
            mixer: false,
            browser: true,
            audio_editor: false,
            performance: false,
            pitch_editor: false,
        }
    }
}

/// Progress of the library scan.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ScanProgress {
    /// Nothing is being scanned.
    #[default]
    Idle,
    /// A scan is running.
    Scanning {
        /// Library folders finished.
        folders_done: usize,
        /// Library folders to scan.
        folders_total: usize,
        /// Audio files found so far.
        files_found: usize,
    },
}

/// A sample being dragged from the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraggedSample {
    /// File to load.
    pub path: PathBuf,
    /// Label shown while dragging.
    pub name: SharedString,
}

/// A pattern being dragged from the pattern picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DraggedPattern {
    /// Pattern to place.
    pub pattern: PatternId,
}

/// A tab of the settings window, in FL's order.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum SettingsTab {
    /// MIDI inputs and note recording.
    #[default]
    Midi,
    /// Audio devices, rate and buffer.
    Audio,
    /// App-wide preferences.
    General,
    /// Library folders and backups.
    File,
    /// Tempo, time signature and timebase.
    Project,
    /// Title, genre, author and notes.
    Info,
    /// Name and version.
    About,
    /// Color theme.
    Appearance,
}

impl SettingsTab {
    /// Every tab in strip order.
    pub const ALL: [Self; 8] = [
        Self::Midi,
        Self::Audio,
        Self::General,
        Self::File,
        Self::Project,
        Self::Info,
        Self::About,
        Self::Appearance,
    ];

    /// The tab's name in the strip.
    pub fn label(self) -> &'static str {
        match self {
            Self::Midi => menu::TAB_MIDI,
            Self::Audio => menu::TAB_AUDIO,
            Self::General => menu::TAB_GENERAL,
            Self::File => menu::TAB_FILE,
            Self::Project => menu::TAB_PROJECT,
            Self::Info => menu::TAB_INFO,
            Self::About => menu::TAB_ABOUT,
            Self::Appearance => menu::TAB_APPEARANCE,
        }
    }

    /// Position in the strip.
    pub fn index(self) -> usize {
        Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0)
    }
}
