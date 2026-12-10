//! Glyph names and the shapes they are drawn from.

use gpui::{Hsla, IntoElement, Pixels};

/// A point on the glyph grid.
pub(crate) type GridPoint = [f32; 2];

/// One glyph of the openstudio icon set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlIcon {
    /// Small down triangle that opens a panel menu.
    MenuTriangle,
    /// Metronome.
    Metronome,
    /// Wait for input before recording.
    WaitForInput,
    /// Count-in before recording.
    CountIn,
    /// Step edit mode.
    StepEdit,
    /// Blend or loop recording.
    BlendRecord,
    /// Typing keyboard to piano.
    TypingKeyboard,
    /// Auto scroll while playing.
    AutoScroll,
    /// Snap magnet.
    Magnet,
    /// Playlist window.
    Playlist,
    /// Channel rack window.
    ChannelRack,
    /// Piano roll window.
    PianoRoll,
    /// Browser window.
    Browser,
    /// Mixer window.
    Mixer,
    /// Plugin picker.
    PluginPicker,
    /// Draw tool.
    Pencil,
    /// Paint tool.
    PaintBrush,
    /// Delete tool, a slashed circle.
    Delete,
    /// Mute tool, a speaker with a cross.
    Mute,
    /// Slip tool, left and right arrows.
    Slip,
    /// Slice tool, a knife.
    Slice,
    /// Select tool, a dashed square.
    Select,
    /// Zoom tool, a magnifier.
    Zoom,
    /// Play the selection, a speaker with waves.
    PlaySelected,
    /// Speaker with a play triangle.
    SpeakerPlay,
    /// Loop arrows.
    Loop,
    /// Graph editor.
    GraphEditor,
    /// Chord stamp.
    ChordStamp,
    /// Scale helper note.
    ScaleNote,
    /// Tools menu wrench.
    Wrench,
    /// Record.
    Record,
    /// Stop.
    Stop,
    /// Play.
    Play,
    /// Pause.
    Pause,
    /// Undo.
    Undo,
    /// Save.
    Save,
    /// Render to file.
    Render,
    /// Help.
    Help,
    /// Minimize a panel.
    Minimize,
    /// Maximize a panel.
    Maximize,
    /// Close a panel.
    Close,
    /// Refresh.
    Refresh,
    /// Collapse all.
    Collapse,
    /// Starred.
    Star,
    /// Folder.
    Folder,
    /// Audio sample.
    Sample,
    /// Plugin.
    Plug,
    /// Lock.
    Lock,
}

impl FlIcon {
    /// Every glyph, in the order of the W1-A list.
    pub const ALL: [FlIcon; 48] = [
        FlIcon::MenuTriangle,
        FlIcon::Metronome,
        FlIcon::WaitForInput,
        FlIcon::CountIn,
        FlIcon::StepEdit,
        FlIcon::BlendRecord,
        FlIcon::TypingKeyboard,
        FlIcon::AutoScroll,
        FlIcon::Magnet,
        FlIcon::Playlist,
        FlIcon::ChannelRack,
        FlIcon::PianoRoll,
        FlIcon::Browser,
        FlIcon::Mixer,
        FlIcon::PluginPicker,
        FlIcon::Pencil,
        FlIcon::PaintBrush,
        FlIcon::Delete,
        FlIcon::Mute,
        FlIcon::Slip,
        FlIcon::Slice,
        FlIcon::Select,
        FlIcon::Zoom,
        FlIcon::PlaySelected,
        FlIcon::SpeakerPlay,
        FlIcon::Loop,
        FlIcon::GraphEditor,
        FlIcon::ChordStamp,
        FlIcon::ScaleNote,
        FlIcon::Wrench,
        FlIcon::Record,
        FlIcon::Stop,
        FlIcon::Play,
        FlIcon::Pause,
        FlIcon::Undo,
        FlIcon::Save,
        FlIcon::Render,
        FlIcon::Help,
        FlIcon::Minimize,
        FlIcon::Maximize,
        FlIcon::Close,
        FlIcon::Refresh,
        FlIcon::Collapse,
        FlIcon::Star,
        FlIcon::Folder,
        FlIcon::Sample,
        FlIcon::Plug,
        FlIcon::Lock,
    ];
}

/// Whether a closed shape is outlined or filled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ink {
    Stroke,
    Fill,
}

/// One piece of a glyph, in grid units.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Shape {
    /// Open stroked polyline.
    Line(&'static [GridPoint]),
    /// Closed polygon.
    Polygon(&'static [GridPoint], Ink),
    /// Closed polygon with a dashed outline.
    Dashed(&'static [GridPoint]),
    /// Axis-aligned rectangle.
    Rect(GridPoint, GridPoint, Ink),
    /// Circle.
    Circle(GridPoint, f32, Ink),
    /// Stroked arc, angles in degrees, clockwise from three o'clock.
    Arc(GridPoint, f32, f32, f32),
}

/// A glyph element, tinted by `color`.
#[derive(IntoElement)]
pub struct FlGlyph {
    pub(crate) icon: FlIcon,
    pub(crate) size: Option<Pixels>,
    pub(crate) color: Option<Hsla>,
}

impl FlGlyph {
    /// Draws `icon` at the default size in the theme text color.
    pub fn new(icon: FlIcon) -> Self {
        Self {
            icon,
            size: None,
            color: None,
        }
    }

    /// Square size of the glyph.
    pub fn size(mut self, size: Pixels) -> Self {
        self.size = Some(size);
        self
    }

    /// Tint.
    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }
}

impl From<FlIcon> for FlGlyph {
    fn from(icon: FlIcon) -> Self {
        Self::new(icon)
    }
}
