//! Glyph names and the shapes they are drawn from.

use gpui::{Hsla, IntoElement, Pixels};

/// A point on the glyph grid.
pub(crate) type GridPoint = [f32; 2];

/// One glyph of the FeatherDAW icon set.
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
    /// Add an item, a plus sign.
    Add,
    /// Step to the previous item, a left chevron.
    Previous,
    /// Step to the next item, a right chevron.
    Next,
    /// Detach a panel into its own window.
    Detach,
    /// CPU load meter, a chip.
    Cpu,
    /// Memory use meter, a RAM stick.
    Memory,
    /// Redo.
    Redo,
    /// Open a project, an open folder with a filled front.
    Open,
    /// Export, an arrow leaving a tray.
    Export,
    /// Pattern play mode, one step row in a frame.
    PatternMode,
    /// Song play mode, staggered clips on lanes.
    SongMode,
    /// Tap tempo, a dot with ripples.
    TempoTap,
    /// Mixer insert track, a fader beside a meter.
    Insert,
    /// Mixer send, a bent arrow.
    Send,
    /// Route to a mixer track, a straight arrow.
    Route,
    /// Effect slot, a slot with an LED.
    FxSlot,
    /// Solo, headphones.
    Solo,
    /// Arm a track for recording, a ringed dot.
    ArmRecord,
    /// Collapsed tree node, a right triangle.
    TreeCollapsed,
    /// Expanded tree node, a down triangle.
    TreeExpanded,
    /// Open folder in the browser tree.
    FolderOpen,
    /// Add a library folder.
    FolderPlus,
    /// Generic file, a page with a folded corner.
    File,
    /// Preset file, a page with a knob.
    Preset,
    /// Project file, a page with clips.
    ProjectFile,
    /// Step sequencer view, two rows of steps.
    StepGrid,
    /// Channel rack options menu, lines with a triangle.
    ChannelOptions,
    /// Detune tool, a note with a wavy pitch line.
    Detune,
    /// Glue notes, two notes pinched together.
    Glue,
    /// Ghost notes, a dashed note behind a solid one.
    GhostNotes,
    /// Pattern clip, a titled block with notes.
    PatternClip,
    /// Clone, two stacked squares.
    Clone,
    /// Performance window, a grid of pads with one filled.
    Performance,
    /// Draw portamento notes, a low note joined to a high one.
    Portamento,
    /// Draw slide notes, a note with a triangle in it.
    Slide,
}

impl FlIcon {
    /// Every glyph: the W1-A list, then the W2 additions.
    pub const ALL: [FlIcon; 83] = [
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
        FlIcon::Add,
        FlIcon::Previous,
        FlIcon::Next,
        FlIcon::Detach,
        FlIcon::Cpu,
        FlIcon::Memory,
        FlIcon::Redo,
        FlIcon::Open,
        FlIcon::Export,
        FlIcon::PatternMode,
        FlIcon::SongMode,
        FlIcon::TempoTap,
        FlIcon::Insert,
        FlIcon::Send,
        FlIcon::Route,
        FlIcon::FxSlot,
        FlIcon::Solo,
        FlIcon::ArmRecord,
        FlIcon::TreeCollapsed,
        FlIcon::TreeExpanded,
        FlIcon::FolderOpen,
        FlIcon::FolderPlus,
        FlIcon::File,
        FlIcon::Preset,
        FlIcon::ProjectFile,
        FlIcon::StepGrid,
        FlIcon::ChannelOptions,
        FlIcon::Detune,
        FlIcon::Glue,
        FlIcon::GhostNotes,
        FlIcon::PatternClip,
        FlIcon::Clone,
        FlIcon::Performance,
        FlIcon::Portamento,
        FlIcon::Slide,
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
