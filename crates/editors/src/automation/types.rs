//! Envelope editor state.

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

use gpui::{Bounds, FocusHandle, Pixels, Subscription};
use studio_core::{AutomationId, AutomationPoint, Tick};

/// Edits the points of one automation envelope.
pub struct AutomationEditor {
    pub(super) id: AutomationId,
    /// Points being dragged, before they are committed.
    pub(super) working: Option<Vec<AutomationPoint>>,
    pub(super) gesture: Option<Gesture>,
    pub(super) selected: BTreeSet<usize>,
    /// Ticks shown across the canvas, fixed while a gesture runs.
    pub(super) span: Option<f64>,
    pub(super) bounds: Rc<Cell<Bounds<Pixels>>>,
    /// Whether new and moved points land on the step grid.
    pub(super) snap: bool,
    /// Where Paste puts copied points: the last click.
    pub(super) cursor: Tick,
    /// Copied points, times from the first.
    pub(super) clipboard: Vec<AutomationPoint>,
    pub(super) lfo: LfoTool,
    pub(super) focus: FocusHandle,
    pub(super) _subscription: Subscription,
}

/// The LFO tool's settings, as indices into the option lists in
/// `config.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct LfoTool {
    pub(super) shape: usize,
    pub(super) rate: usize,
    pub(super) amplitude: usize,
    pub(super) phase: usize,
    pub(super) tension: usize,
}

/// What a left-button drag changes.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Gesture {
    /// Moves the selection, led by the point grabbed.
    Move {
        anchor: usize,
        origin: Vec<AutomationPoint>,
    },
    /// Scales the selected values: Alt-drag.
    Scale {
        start_y: f32,
        origin: Vec<AutomationPoint>,
    },
    /// Bends the segment after a point.
    Tension {
        index: usize,
        start_y: f32,
        start: f32,
    },
    /// Selects the points inside a box: Shift-drag on empty canvas.
    Select { from: (f32, f32), to: (f32, f32) },
}
