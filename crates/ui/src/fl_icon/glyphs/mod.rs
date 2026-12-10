//! Glyph geometry on a 16-unit grid, drawn by openstudio.

mod chrome;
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
        }
    }
}
