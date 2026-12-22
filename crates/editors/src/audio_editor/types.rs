//! Audio editor state.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use gpui::{Bounds, EventEmitter, FocusHandle, Pixels, SharedString, Subscription};
use studio_core::{FadeCurve, SampleTarget, WaveformPeaks};
use studio_media::edit::{EditSession, FrameRange};

/// The editor panel. Edits change only the open copy until it is saved.
///
/// Decoding, edits, undo and saving run on background threads. The session
/// moves there and back, so `session` is `None` meanwhile and every button
/// that needs it is off; `file` and `peaks` keep the waveform on screen,
/// where it can still be zoomed, scrolled and selected.
pub struct AudioEditor {
    pub(super) focus: FocusHandle,
    pub(super) session: Option<EditSession>,
    pub(super) file: Option<OpenFile>,
    pub(super) peaks: Option<Arc<WaveformPeaks>>,
    /// Counts requests to open a file, so only the latest one shows.
    pub(super) requested: u64,
    /// Counts opened files, so work on an earlier file is dropped.
    pub(super) opened: u64,
    /// The clip or channel that plays the file, for Save to project.
    pub(super) target: Option<SampleTarget>,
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
    /// Whether finished selections move to zero crossings.
    pub(super) snap: bool,
    /// Shape of the fade buttons.
    pub(super) curve: FadeCurve,
    /// Noise reduction, 0 to 1.
    pub(super) noise_amount: f32,
    /// Whether the audio input is being recorded.
    pub(super) recording: bool,
    /// The waveform's bounds at the last paint, for mouse positions.
    pub(super) wave_bounds: Rc<Cell<Bounds<Pixels>>>,
    /// The file last written, while it still matches the open audio.
    pub(super) saved: Option<PathBuf>,
    /// Status line text.
    pub(super) status: SharedString,
    /// The workspace open request this editor loaded last.
    pub(super) request: u64,
    pub(super) _subscriptions: Vec<Subscription>,
}

/// Facts about the open audio, kept while the session is away.
#[derive(Debug, Clone)]
pub(super) struct OpenFile {
    pub(super) source: Option<PathBuf>,
    pub(super) frames: usize,
    pub(super) sample_rate: u32,
    pub(super) channels: u16,
    pub(super) dirty: bool,
}

impl OpenFile {
    pub(super) fn of(session: &EditSession) -> Self {
        let doc = session.doc();
        Self {
            source: session.source().map(Path::to_path_buf),
            frames: doc.frames(),
            sample_rate: doc.sample_rate,
            channels: doc.channels(),
            dirty: session.is_dirty(),
        }
    }
}

/// What the editor asks the workspace, which owns the audio input, to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioEditorEvent {
    /// Start recording the audio input, or stop and hand the take back.
    ToggleRecording,
}

impl EventEmitter<AudioEditorEvent> for AudioEditor {}
