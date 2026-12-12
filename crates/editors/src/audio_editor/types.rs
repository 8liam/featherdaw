//! Audio editor state.

use std::cell::Cell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Bounds, FocusHandle, Pixels, SharedString, Subscription};
use studio_core::WaveformPeaks;
use studio_media::edit::{EditSession, FrameRange};

/// The editor panel. Edits change only the open copy until it is saved.
pub struct AudioEditor {
    pub(super) focus: FocusHandle,
    pub(super) session: Option<EditSession>,
    pub(super) peaks: Option<Arc<WaveformPeaks>>,
    /// First frame shown.
    pub(super) view_start: usize,
    /// Frames shown across the waveform's width.
    pub(super) view_frames: usize,
    /// The selected frames, never empty.
    pub(super) selection: Option<FrameRange>,
    /// Where pastes and inserted silence go when nothing is selected.
    pub(super) cursor: usize,
    /// Frame a selection drag started at.
    pub(super) anchor: Option<usize>,
    /// The waveform's bounds at the last paint, for mouse positions.
    pub(super) wave_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// The file last written by Save as or Send to playlist, while it still
    /// matches the open audio.
    pub(super) saved: Option<PathBuf>,
    /// Status line text.
    pub(super) status: SharedString,
    /// The workspace open request this editor loaded last.
    pub(super) request: u64,
    pub(super) _subscriptions: Vec<Subscription>,
}
