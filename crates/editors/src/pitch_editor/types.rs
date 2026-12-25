//! Pitch editor state.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::{Arc, OnceLock};

use gpui::{Bounds, FocusHandle, Pixels, Point, SharedString, Subscription};
use studio_core::ClipId;
use studio_media::edit::AudioDoc;
use studio_media::pitch::{PitchDoc, VoiceMarks};

/// The editor panel. Edits of a clip are saved in the project, but nothing
/// sounds different until they are rendered or written to a pattern.
pub struct PitchEditor {
    pub(super) focus: FocusHandle,
    pub(super) voice: Option<Voice>,
    /// Indexes of the selected notes.
    pub(super) selection: BTreeSet<usize>,
    pub(super) view: View,
    pub(super) drag: Option<Drag>,
    /// Whether the pointer is over the end of a note.
    pub(super) over_edge: bool,
    /// The key grid's bounds at the last paint, for mouse positions.
    pub(super) grid: Rc<Cell<Bounds<Pixels>>>,
    /// Status line text.
    pub(super) status: SharedString,
    /// Whether a render runs.
    pub(super) busy: bool,
    /// The workspace open request this editor loaded last.
    pub(super) request: u64,
    pub(super) _subscriptions: Vec<Subscription>,
}

/// An open file with its notes and their edit history.
pub(super) struct Voice {
    pub(super) path: PathBuf,
    /// The clip a render goes into.
    pub(super) clip: Option<ClipId>,
    pub(super) audio: Arc<AudioDoc>,
    /// The periods of `audio`, found by the first render that needs them.
    pub(super) marks: Arc<OnceLock<VoiceMarks>>,
    pub(super) doc: PitchDoc,
    /// `PitchDoc::shifts` of `doc`.
    pub(super) shifts: Arc<Vec<f32>>,
    /// Level of the loudest hop.
    pub(super) loudest: f32,
    /// `doc` as it was before the running drag.
    pub(super) held: Option<PitchDoc>,
    pub(super) undo: Vec<PitchDoc>,
    pub(super) redo: Vec<PitchDoc>,
    /// The notes as detected, before any saved edits.
    pub(super) heard: PitchDoc,
    /// The notes last saved to or read from the project.
    pub(super) kept: PitchDoc,
}

/// The part of the grid on screen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct View {
    /// First frame of the result shown.
    pub(super) start: f64,
    /// Frames across the grid's width.
    pub(super) frames: f64,
    /// Pitch at the grid's top edge, in MIDI keys.
    pub(super) top: f32,
    /// Height of one key.
    pub(super) row: f32,
}

/// What a press on the grid does as the pointer moves.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Drag {
    pub(super) kind: DragKind,
    pub(super) from: Point<Pixels>,
    /// Whether the pointer moved far enough to change anything.
    pub(super) moved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DragKind {
    /// Moves the pitch of the selection; the index is the grabbed note.
    Pitch(usize),
    /// Stretches one note by an end.
    Edge(usize, Edge),
    /// Selects the notes in a rectangle.
    Marquee,
}

/// An end of a note.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Edge {
    Start,
    End,
}
