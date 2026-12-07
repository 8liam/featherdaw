//! Overlay types.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::Task;

/// Timing of recently drawn frames.
#[derive(Default)]
pub(super) struct FrameStats {
    /// Start of the frame being drawn.
    pub(super) begun: Option<Instant>,
    /// Render to paint time of the last frames.
    pub(super) costs: VecDeque<Duration>,
    /// When the frames of the last second ended.
    pub(super) ends: VecDeque<Instant>,
    /// Frames drawn since launch.
    pub(super) total: u64,
}

/// What the overlay shows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Summary {
    pub(super) fps: usize,
    pub(super) p50: Duration,
    pub(super) p99: Duration,
    pub(super) frames: u64,
}

/// Records frames always and draws its box when shown. It never asks for a
/// frame of its own, so an idle app stays at zero.
pub(crate) struct DebugOverlay {
    pub(super) stats: Rc<RefCell<FrameStats>>,
    pub(super) launched: Instant,
    pub(super) shown: bool,
    pub(super) log: Option<Task<()>>,
}
