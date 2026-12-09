//! Envelope editor state.

use std::cell::Cell;
use std::rc::Rc;

use gpui::{Bounds, Pixels, Subscription};
use studio_core::{AutomationId, AutomationPoint};

/// Edits the points of one automation envelope.
pub struct AutomationEditor {
    pub(super) id: AutomationId,
    /// Points being dragged, before they are committed.
    pub(super) working: Option<Vec<AutomationPoint>>,
    pub(super) gesture: Option<Gesture>,
    pub(super) selected: Option<usize>,
    /// Ticks shown across the canvas, fixed while a gesture runs.
    pub(super) span: Option<f64>,
    pub(super) bounds: Rc<Cell<Bounds<Pixels>>>,
    pub(super) _subscription: Subscription,
}

/// What a left-button drag changes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Gesture {
    /// Moves a point.
    Point(usize),
    /// Bends the segment after a point.
    Tension {
        index: usize,
        start_y: f32,
        start: f32,
    },
}
