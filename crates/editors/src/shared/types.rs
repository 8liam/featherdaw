//! Shared timeline and editor state.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    Bounds, Entity, FocusHandle, MouseButton, Pixels, Point, Subscription, point, px, size,
};
use studio_core::{ChannelId, Clip, Note, PatternId, Snap, TempoMap, Tick, TimeSignature};
use studio_state::EditTool;

use super::config::*;
use super::resize::ResizeEdge;
use super::selection::{Selection, Spans};

mod drawing;
mod editor;
mod model;
mod properties;

pub(crate) use drawing::{paint_play_marker, paint_playhead, quad};
pub(crate) use editor::{Editor, edits::apply_batch};
use editor::{Playhead, Surface};
pub(crate) use model::pattern_length;
use properties::Properties;
pub(crate) use properties::Target;

/// Where an editor shows its toolbar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolbarPlacement {
    /// A row at the top of the editor.
    InEditor,
    /// Only in the view from `header_controls()`, for the panel title bar.
    PanelHeader,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Playlist,
    PianoRoll,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Item {
    Clip { clip: Clip, row: usize },
    Note(Note),
}

impl Item {
    pub(crate) fn id(&self) -> u64 {
        match self {
            Self::Clip { clip, .. } => clip.id.0,
            Self::Note(note) => note.id.0,
        }
    }

    pub(crate) fn start(&self) -> Tick {
        match self {
            Self::Clip { clip, .. } => clip.start,
            Self::Note(note) => note.start,
        }
    }

    pub(crate) fn length(&self) -> Tick {
        match self {
            Self::Clip { clip, .. } => clip.length,
            Self::Note(note) => note.length,
        }
    }

    pub(crate) fn end(&self) -> Tick {
        self.start().saturating_add(self.length())
    }

    pub(crate) fn row(&self) -> usize {
        match self {
            Self::Clip { row, .. } => *row,
            Self::Note(note) => usize::from(MAX_KEY.saturating_sub(note.key)),
        }
    }

    pub(crate) fn muted(&self) -> bool {
        match self {
            Self::Clip { clip, .. } => clip.muted,
            Self::Note(note) => note.muted,
        }
    }

    pub(crate) fn with_mute(mut self, muted: bool) -> Self {
        match &mut self {
            Self::Clip { clip, .. } => clip.muted = muted,
            Self::Note(note) => note.muted = muted,
        }
        self
    }

    pub(crate) fn with_time(mut self, start: Tick, length: Tick) -> Self {
        match &mut self {
            Self::Clip { clip, .. } => {
                clip.start = start;
                clip.length = length;
            }
            Self::Note(note) => {
                note.start = start;
                note.length = length;
            }
        }
        self
    }
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Layout {
    pub(crate) bounds: Bounds<Pixels>,
    pub(crate) header: Pixels,
    pub(crate) ruler: Pixels,
    pub(crate) velocity: Pixels,
}

impl Layout {
    pub(crate) fn grid(self) -> Bounds<Pixels> {
        Bounds::new(
            self.bounds.origin + point(self.header, self.ruler),
            size(
                (self.bounds.size.width - self.header).max(px(0.0)),
                (self.bounds.size.height - self.ruler - self.velocity).max(px(0.0)),
            ),
        )
    }

    pub(crate) fn width(self) -> f32 {
        f32::from(self.grid().size.width)
    }
}

#[derive(Default)]
pub(super) struct Model {
    pub(super) items: Vec<Item>,
    pub(super) spans: Spans,
    /// The later passes of a looped piano roll channel: copies of its notes
    /// that play but cannot be edited, sorted by start.
    pub(super) repeats: Vec<Item>,
    pub(super) repeat_spans: Spans,
    /// How often the piano roll channel's lane repeats in the pattern.
    pub(super) lane_loop: Option<Tick>,
    /// Other channels' notes in the piano roll pattern, sorted by start.
    pub(super) ghosts: Vec<Item>,
    pub(super) ghost_spans: Spans,
    /// Channel of each ghost note, by note id.
    pub(super) ghost_channels: std::collections::HashMap<u64, ChannelId>,
    pub(super) rows: Vec<f32>,
    pub(super) tracks: Vec<studio_core::PlaylistTrackId>,
    pub(super) track_names: Vec<gpui::SharedString>,
    pub(super) signature: TimeSignature,
    /// Bars of the timeline: time signature markers change them in the
    /// playlist.
    pub(super) meter: crate::shared::meter::Meter,
    /// Song ticks to seconds. Read for the playlist only.
    pub(super) tempo: TempoMap,
    pub(super) pattern_end: Tick,
    /// The piano roll pattern's automation of the piano roll channel, one
    /// per channel setting, for the event lane.
    pub(super) envelopes: Vec<LaneEnvelope>,
}

/// A pattern envelope of the piano roll channel.
pub(super) struct LaneEnvelope {
    pub(super) id: studio_core::AutomationId,
    pub(super) param: studio_core::ChannelAutomation,
    pub(super) points: Vec<studio_core::AutomationPoint>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Settings {
    pub(super) pattern: PatternId,
    pub(super) channel: Option<ChannelId>,
    pub(super) snap: Snap,
    pub(super) tool: EditTool,
    pub(super) typing_piano: bool,
    /// Whether ghost notes show.
    pub(super) ghosts: bool,
    /// The workspace ghost settings revision this model was read with.
    pub(super) ghost_revision: u64,
}

pub(super) struct Gesture {
    pub(super) button: MouseButton,
    pub(super) origin: Point<Pixels>,
    pub(super) last: Point<Pixels>,
    pub(super) mode: Mode,
}

pub(super) enum Mode {
    Pan,
    Move {
        anchor: Item,
        originals: Vec<Item>,
        clone: bool,
        new: bool,
    },
    /// Dragging an edge of `anchor`; every original's edge moves with it.
    Resize {
        anchor: Item,
        originals: Vec<Item>,
        edge: ResizeEdge,
    },
    Brush {
        tool: EditTool,
        visited: Selection,
    },
    Select {
        base: Selection,
        hit: Option<u64>,
    },
    Slice,
    Zoom,
    /// Dragging a bar in the event lane.
    Lane {
        note: Note,
    },
    /// Drawing (or with `erase`, removing) points of one note's curve in
    /// the event lane.
    Curve {
        note: Note,
        kind: studio_core::ExpressionKind,
        erase: bool,
        /// Semitones the lane spans up and down, fixed for the drag.
        span: f32,
    },
    /// Drawing (or with `erase`, removing) pattern automation events of
    /// `param` in the event lane.
    Envelope {
        param: studio_core::ChannelAutomation,
        erase: bool,
    },
    /// Ctrl+drag on the playlist ruler: the time selection from `anchor`.
    RulerSelect {
        anchor: Tick,
    },
    /// Slip tool drag: `item`'s content slides under its fixed edges.
    Slip(Item),
    /// Dragging an audio clip's fade handle.
    Fade {
        item: Item,
        edge: crate::playlist::fades::FadeEdge,
    },
    /// Dragging an audio clip's gain handle.
    Gain(Item),
}

#[derive(Default)]
pub(super) struct Preview {
    pub(super) items: Vec<Item>,
    pub(super) hidden: Selection,
    pub(super) rectangle: Option<Bounds<Pixels>>,
    pub(super) slice_x: Option<Pixels>,
    /// Time selection while it is dragged on the ruler.
    pub(super) loop_region: Option<studio_core::LoopRegion>,
    /// Pattern automation events while they are drawn in the event lane.
    pub(super) envelope: Option<Vec<studio_core::AutomationPoint>>,
}

#[derive(Clone, Copy)]
pub(super) enum Change {
    Add,
    Replace,
    Remove,
}

type SharedLayout = Rc<Cell<Layout>>;
type EditorParts = (
    Entity<Surface>,
    Entity<Playhead>,
    Vec<Subscription>,
    FocusHandle,
);
