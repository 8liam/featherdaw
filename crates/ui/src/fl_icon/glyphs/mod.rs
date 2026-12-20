//! Glyph geometry on a 16-unit grid, drawn by FeatherDAW.

mod browser;
mod chrome;
mod mixer;
mod record;
mod tools;
mod transport;
mod windows;

use super::types::{FlIcon, Shape};

impl FlIcon {
    /// The shapes this glyph is drawn from.
    pub(crate) fn shapes(self) -> &'static [Shape] {
        match self {
            FlIcon::MenuTriangle => chrome::MENU_TRIANGLE,
            FlIcon::Metronome => record::METRONOME,
            FlIcon::WaitForInput => record::WAIT_FOR_INPUT,
            FlIcon::CountIn => record::COUNT_IN,
            FlIcon::StepEdit => record::STEP_EDIT,
            FlIcon::BlendRecord => record::BLEND_RECORD,
            FlIcon::TypingKeyboard => record::TYPING_KEYBOARD,
            FlIcon::AutoScroll => record::AUTO_SCROLL,
            FlIcon::Magnet => tools::MAGNET,
            FlIcon::Playlist => windows::PLAYLIST,
            FlIcon::ChannelRack => windows::CHANNEL_RACK,
            FlIcon::PianoRoll => windows::PIANO_ROLL,
            FlIcon::Browser => windows::BROWSER,
            FlIcon::Mixer => windows::MIXER,
            FlIcon::PluginPicker => windows::PLUGIN_PICKER,
            FlIcon::Pencil => tools::PENCIL,
            FlIcon::PaintBrush => tools::PAINT_BRUSH,
            FlIcon::Delete => tools::DELETE,
            FlIcon::Mute => tools::MUTE,
            FlIcon::Slip => tools::SLIP,
            FlIcon::Slice => tools::SLICE,
            FlIcon::Select => tools::SELECT,
            FlIcon::Zoom => tools::ZOOM,
            FlIcon::PlaySelected => tools::PLAY_SELECTED,
            FlIcon::SpeakerPlay => tools::SPEAKER_PLAY,
            FlIcon::Loop => transport::LOOP,
            FlIcon::GraphEditor => tools::GRAPH_EDITOR,
            FlIcon::ChordStamp => tools::CHORD_STAMP,
            FlIcon::ScaleNote => tools::SCALE_NOTE,
            FlIcon::Wrench => tools::WRENCH,
            FlIcon::Record => transport::RECORD,
            FlIcon::Stop => transport::STOP,
            FlIcon::Play => transport::PLAY,
            FlIcon::Pause => transport::PAUSE,
            FlIcon::Undo => transport::UNDO,
            FlIcon::Save => transport::SAVE,
            FlIcon::Render => transport::RENDER,
            FlIcon::Help => chrome::HELP,
            FlIcon::Minimize => chrome::MINIMIZE,
            FlIcon::Maximize => chrome::MAXIMIZE,
            FlIcon::Close => chrome::CLOSE,
            FlIcon::Refresh => chrome::REFRESH,
            FlIcon::Collapse => chrome::COLLAPSE,
            FlIcon::Star => chrome::STAR,
            FlIcon::Folder => chrome::FOLDER,
            FlIcon::Sample => chrome::SAMPLE,
            FlIcon::Plug => chrome::PLUG,
            FlIcon::Lock => chrome::LOCK,
            FlIcon::Add => chrome::ADD,
            FlIcon::Previous => chrome::PREVIOUS,
            FlIcon::Next => chrome::NEXT,
            FlIcon::Detach => chrome::DETACH,
            FlIcon::Cpu => chrome::CPU,
            FlIcon::Memory => chrome::MEMORY,
            FlIcon::Redo => transport::REDO,
            FlIcon::Open => transport::OPEN,
            FlIcon::Export => transport::EXPORT,
            FlIcon::PatternMode => transport::PATTERN_MODE,
            FlIcon::SongMode => transport::SONG_MODE,
            FlIcon::TempoTap => transport::TEMPO_TAP,
            FlIcon::Insert => mixer::INSERT,
            FlIcon::Send => mixer::SEND,
            FlIcon::Route => mixer::ROUTE,
            FlIcon::FxSlot => mixer::FX_SLOT,
            FlIcon::Solo => mixer::SOLO,
            FlIcon::ArmRecord => mixer::ARM_RECORD,
            FlIcon::TreeCollapsed => browser::TREE_COLLAPSED,
            FlIcon::TreeExpanded => browser::TREE_EXPANDED,
            FlIcon::FolderOpen => browser::FOLDER_OPEN,
            FlIcon::FolderPlus => browser::FOLDER_PLUS,
            FlIcon::File => browser::FILE,
            FlIcon::Preset => browser::PRESET,
            FlIcon::ProjectFile => browser::PROJECT_FILE,
            FlIcon::StepGrid => tools::STEP_GRID,
            FlIcon::ChannelOptions => tools::CHANNEL_OPTIONS,
            FlIcon::Detune => tools::DETUNE,
            FlIcon::Glue => tools::GLUE,
            FlIcon::GhostNotes => tools::GHOST_NOTES,
            FlIcon::PatternClip => tools::PATTERN_CLIP,
            FlIcon::Clone => tools::CLONE,
        }
    }
}
