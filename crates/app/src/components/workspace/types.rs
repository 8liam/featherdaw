//! Workspace types.

use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use gpui::component::dialog::DialogId;
use gpui::component::resizable::ResizableState;
use gpui::{Entity, FocusHandle, Subscription};
use studio_control::{MidiModeSpec, ScaleSpec};
use studio_core::{PanelKind, ProcessorKey};
use studio_editors::{AudioEditor, PianoRoll, PitchEditor, Playlist};
use studio_engine::EngineError;
use studio_panels::{Browser, ChannelRack, EditorPane, Mixer, Performance, Toolbar};
use studio_project::{AppSettings, BuiltinTemplate};
use studio_state::PanelVisibility;
use studio_ui::{FloatingPanel, PanelSpace};

use super::plugin_place::Area;
use crate::components::debug_overlay::DebugOverlay;
use crate::utils::LaunchOptions;

/// Everything startup hands to the main window.
pub(crate) struct Launch {
    pub(crate) options: LaunchOptions,
    pub(crate) started: Instant,
    pub(crate) settings: AppSettings,
    pub(crate) audio_error: Option<EngineError>,
    pub(crate) midi: Rc<dyn crate::audio::midi::Backend>,
    pub(crate) autosave: Option<crate::autosave::Autosave>,
}

/// A panel of the window: one of the fixed ones, which the project saves, or
/// the editor of a plugin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PanelId {
    Fixed(PanelKind),
    Plugin(ProcessorKey),
}

impl From<PanelKind> for PanelId {
    fn from(kind: PanelKind) -> Self {
        Self::Fixed(kind)
    }
}

impl From<ProcessorKey> for PanelId {
    fn from(key: ProcessorKey) -> Self {
        Self::Plugin(key)
    }
}

/// The open editor of a plugin. Its frame is in `Workspace::floating`.
pub(super) struct PluginPanel {
    pub(super) key: ProcessorKey,
    pub(super) pane: Entity<EditorPane>,
    /// False while the playlist is shown alone.
    pub(super) visible: bool,
    /// Whether it has a place. Until its height is known it is laid out but
    /// not drawn.
    pub(super) placed: bool,
    /// Whether that place stands: its plugin has loaded, or the user moved it.
    pub(super) settled: bool,
    /// The width and height it last got from the workspace.
    pub(super) size: (f32, f32),
    /// Whether the height follows the editor, until the user resizes it.
    pub(super) follows: bool,
    /// The panel it was opened from.
    pub(super) opener: Option<Area>,
    /// Place in the tab order, after the fixed panels.
    pub(super) order: isize,
    pub(super) _subscriptions: [Subscription; 2],
}

/// Where a closed plugin panel was.
#[derive(Debug, Clone, Copy)]
pub(super) struct PluginPlace {
    pub(super) area: Area,
    pub(super) follows: bool,
}

/// A floating panel and the focus handle of its content.
pub(super) struct Floating {
    pub(super) id: PanelId,
    pub(super) frame: Entity<FloatingPanel>,
    pub(super) focus: FocusHandle,
}

/// What to do once unsaved changes are dealt with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Pending {
    /// Ask for a project and open it.
    OpenPicked,
    /// Ask for a zipped project, unpack it and open it.
    OpenPackagePicked,
    /// Start a new project from a built-in template.
    NewFromTemplate(BuiltinTemplate),
    /// Ask for a template file and start a new project from it.
    NewFromUserTemplate,
    /// Open this project.
    Open(PathBuf),
    /// Open the bundled demo song as an unsaved copy.
    OpenDemo(PathBuf),
    /// Leave the app.
    Quit,
}

/// Where a save writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SaveTarget {
    /// The current file, or a new one.
    Current,
    /// A file the user picks.
    Pick,
    /// A numbered copy beside the current file.
    NewVersion,
}

/// Owns the layout of the main window.
pub(crate) struct Workspace {
    pub(super) focus_handle: FocusHandle,
    pub(super) toolbar: Entity<Toolbar>,
    pub(super) browser: Entity<Browser>,
    pub(super) playlist: Entity<Playlist>,
    pub(super) channel_rack: Entity<ChannelRack>,
    pub(super) piano_roll: Entity<PianoRoll>,
    pub(super) mixer: Entity<Mixer>,
    pub(super) audio_editor: Entity<AudioEditor>,
    pub(super) performance: Entity<Performance>,
    pub(super) pitch_editor: Entity<PitchEditor>,
    pub(super) floating: Vec<Floating>,
    /// The area the floating panels stick to.
    pub(super) space: Entity<PanelSpace>,
    /// Holds the playlist and its title bar.
    pub(super) playlist_frame: FocusHandle,
    /// Floating panels, back to front.
    pub(super) stack: Vec<PanelId>,
    /// Open plugin editors, in the order they were opened.
    pub(super) plugins: Vec<PluginPanel>,
    /// Places of closed plugin editors, until the project closes.
    pub(super) plugin_places: HashMap<ProcessorKey, PluginPlace>,
    /// Size of the area the panels float over, as last drawn.
    pub(super) desk_size: Rc<Cell<Area>>,
    /// Panels to bring back when the playlist leaves full size.
    pub(super) restore: Option<PanelVisibility>,
    pub(super) split: Entity<ResizableState>,
    pub(super) browser_width: f32,
    pub(super) live: super::live_input::LiveInput,
    pub(super) take: Option<super::recording::Take>,
    /// The input being recorded for the audio editor.
    pub(super) editor_input: Option<crate::audio::input::InputCapture>,
    /// The input stream live monitoring hears, while a track monitors.
    pub(super) monitor: Option<crate::audio::monitor::MonitorStream>,
    /// Brings audio back when devices fail or return.
    pub(super) devices: super::device_watch::DeviceWatch,
    pub(super) exporting: bool,
    pub(super) overlay: DebugOverlay,
    /// The command palette or shortcuts sheet last opened. It closes when a
    /// quit or open asks about unsaved changes.
    pub(super) transient: Option<DialogId>,
    pub(super) _subscriptions: Vec<Subscription>,
}

/// File formats the export dialog offers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ExportFormat {
    /// 16-bit WAV.
    #[default]
    Wav16,
    /// 24-bit WAV.
    Wav24,
    /// 32-bit float WAV.
    WavFloat,
    /// 16-bit FLAC.
    Flac16,
    /// 24-bit FLAC.
    Flac24,
    /// MP3.
    Mp3,
    /// Ogg Vorbis.
    Ogg,
}

/// What plays the notes of a conversion to MIDI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum MidiPlayOn {
    /// The rack's kick, snare and hat channels; a new channel when the notes
    /// are not drums.
    #[default]
    Rack,
    /// A new synth or Drum Synth channel.
    New,
    /// The selected channel.
    Selected,
}

impl MidiPlayOn {
    /// The choice as the dialog shows it for `mode`.
    pub(super) fn shown(self, mode: MidiModeSpec) -> Self {
        match self {
            Self::Rack if mode != MidiModeSpec::Drums => Self::New,
            shown => shown,
        }
    }
}

/// What the Convert to MIDI dialog chose. `None` is the default of
/// [`studio_control::AudioToMidiSpec`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct MidiChoice {
    /// What the audio holds.
    pub(crate) mode: MidiModeSpec,
    /// Quantize grid in ticks.
    pub(crate) grid: Option<u64>,
    /// Shortest note kept.
    pub(crate) min_note_ms: Option<f64>,
    /// Keep slides and vibrato.
    pub(crate) bends: bool,
    /// Most notes in a chord.
    pub(crate) voices: Option<u8>,
    /// How faint an onset counts.
    pub(crate) sensitivity: Option<f32>,
    /// Scale that keys snap to.
    pub(crate) scale: Option<ScaleSpec>,
    /// Root of the scale, 0 (C) to 11.
    pub(crate) root: u8,
    /// What plays the notes.
    pub(crate) play_on: MidiPlayOn,
    /// Add to the current pattern instead of a new one.
    pub(crate) current_pattern: bool,
}

impl Default for MidiChoice {
    fn default() -> Self {
        Self {
            mode: MidiModeSpec::Melodic,
            grid: None,
            min_note_ms: None,
            bends: false,
            voices: None,
            sensitivity: None,
            scale: None,
            root: 0,
            play_on: MidiPlayOn::default(),
            current_pattern: false,
        }
    }
}

/// What the export dialog chose.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ExportChoice {
    /// File format.
    pub(crate) format: ExportFormat,
    /// Sound past the end.
    pub(crate) tail: studio_control::TailSpec,
    /// Render only the playlist loop region.
    pub(crate) loop_region: bool,
    /// One file per mixer track plus the master, into a folder.
    pub(crate) stems: bool,
    /// Frames per second; `None` is the engine rate.
    pub(crate) sample_rate: Option<u32>,
    /// MP3 bitrate in kbps.
    pub(crate) mp3_kbps: u32,
    /// TPDF dither when reducing to 16 or 24 bits.
    pub(crate) dither: bool,
    /// Gain once the render is measured.
    pub(crate) level: studio_engine::LevelMode,
    /// Render only the current pattern (FL's pattern mode).
    pub(crate) pattern: bool,
}

impl Default for ExportChoice {
    fn default() -> Self {
        Self {
            format: ExportFormat::default(),
            tail: studio_control::TailSpec::default(),
            loop_region: false,
            stems: false,
            sample_rate: None,
            mp3_kbps: studio_control::config::DEFAULT_MP3_KBPS,
            dither: studio_control::config::DEFAULT_DITHER,
            level: studio_engine::LevelMode::Off,
            pattern: false,
        }
    }
}
