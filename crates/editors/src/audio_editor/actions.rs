//! Edits, history, zoom, recording, saving and sending to the playlist.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{Context, KeyBinding};
use studio_core::{SampleSource, SampleTarget};
use studio_media::edit::{
    AudioDoc, AudioEditError, EditOp, EditSession, FrameRange, SAMPLES_DIR, load_audio_at,
    unused_output,
};
use studio_state::AppState;

use super::config::*;
use super::types::{AudioEditor, AudioEditorEvent, OpenFile};

gpui::actions!(
    AudioEditor,
    [Undo, Redo, Cut, Copy, Paste, Delete, SelectAll]
);

/// The editor's bindings, in its focus context outside text inputs.
pub fn key_bindings() -> Vec<KeyBinding> {
    let context = format!("{KEY_CONTEXT} && !Input");
    let context = Some(context.as_str());
    vec![
        KeyBinding::new(UNDO_KEY, Undo, context),
        KeyBinding::new(REDO_KEY, Redo, context),
        KeyBinding::new(CUT_KEY, Cut, context),
        KeyBinding::new(COPY_KEY, Copy, context),
        KeyBinding::new(PASTE_KEY, Paste, context),
        KeyBinding::new(DELETE_KEY, Delete, context),
        KeyBinding::new(BACKSPACE_KEY, Delete, context),
        KeyBinding::new(SELECT_ALL_KEY, SelectAll, context),
    ]
}

/// An edit a toolbar button or key asks for, before it has a range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Action {
    Cut,
    Copy,
    Paste,
    Delete,
    Trim,
    Silence,
    Normalize(Target),
    RemoveDc,
    /// Crossfade length in seconds.
    Loop(f64),
    LearnNoise,
    ReduceNoise,
    Reverse,
    FadeIn,
    FadeOut,
    Gain(f32),
    InsertSilence,
}

impl AudioEditor {
    /// Opens `path`, decoding it off the main thread. `target` is the clip
    /// or channel that plays it.
    pub(super) fn load(
        &mut self,
        path: PathBuf,
        target: Option<SampleTarget>,
        cx: &mut Context<Self>,
    ) {
        self.status = format!("{LOADING} {}", file_name(&path)).into();
        self.requested += 1;
        let requested = self.requested;
        cx.notify();
        let task = cx.background_executor().spawn(async move {
            match EditSession::open(&path) {
                Ok(session) => {
                    let peaks = session.doc().peaks();
                    Ok((session, peaks))
                }
                Err(error) => Err((path, error)),
            }
        });
        cx.spawn(async move |this, cx| {
            let opened = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.requested != requested {
                    return;
                }
                match opened {
                    Ok((session, peaks)) => {
                        this.peaks = Some(Arc::new(peaks));
                        this.set_session(session, target);
                    }
                    Err((path, error)) => {
                        this.status = format!("{OPEN_FAILED} {}: {error}", file_name(&path)).into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn set_session(&mut self, session: EditSession, target: Option<SampleTarget>) {
        let file = OpenFile::of(&session);
        self.view_start = 0;
        self.view_frames = file.frames.max(MIN_VIEW_FRAMES);
        self.selection = None;
        self.cursor = 0;
        self.saved = None;
        self.target = target;
        self.status = file
            .source
            .as_deref()
            .map(|path| file_name(path).into())
            .unwrap_or_default();
        self.file = Some(file);
        self.session = Some(session);
        self.opened += 1;
    }

    /// Runs `work` on the session in the background, then `done` with its
    /// result on the main thread. `redraw` recomputes the waveform too.
    /// Nothing happens while other work holds the session.
    fn run<T: Send + 'static>(
        &mut self,
        name: &str,
        redraw: bool,
        work: impl FnOnce(&mut EditSession) -> Result<T, AudioEditError> + Send + 'static,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let Some(mut session) = self.session.take() else {
            return;
        };
        self.status = format!("{WORKING} {name}").into();
        cx.notify();
        let opened = self.opened;
        let task = cx.background_executor().spawn(async move {
            let result = work(&mut session);
            let peaks = (redraw && result.is_ok()).then(|| session.doc().peaks());
            (session, result, peaks)
        });
        cx.spawn(async move |this, cx| {
            let (session, result, peaks) = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.opened != opened {
                    return;
                }
                this.file = Some(OpenFile::of(&session));
                this.session = Some(session);
                if let Some(peaks) = peaks {
                    this.peaks = Some(Arc::new(peaks));
                }
                match result {
                    Ok(value) => done(this, value, cx),
                    Err(error) => this.status = error.to_string().into(),
                }
                this.keep_inside();
                cx.notify();
            });
        })
        .detach();
    }

    /// Frames in the open audio.
    pub(super) fn frames(&self) -> usize {
        self.file.as_ref().map_or(0, |file| file.frames)
    }

    fn whole(&self) -> FrameRange {
        FrameRange::new(0, self.frames())
    }

    /// Turns an action into an op on the selection, the whole file or the
    /// cursor, and applies it.
    pub(super) fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(file) = self.file.as_ref().filter(|_| self.session.is_some()) else {
            return;
        };
        let frames_in = |seconds: f64| (seconds * f64::from(file.sample_rate)).round() as usize;
        let selected = self.selection;
        let range = selected.unwrap_or_else(|| self.whole());
        let at = selected.map_or(self.cursor, |range| range.start);
        let curve = self.curve;
        let needs_selection = |make: fn(FrameRange) -> EditOp| selected.map(make);
        let op = match action {
            Action::Cut => needs_selection(|range| EditOp::Cut { range }),
            Action::Copy => needs_selection(|range| EditOp::Copy { range }),
            Action::Delete => needs_selection(|range| EditOp::Delete { range }),
            Action::Trim => needs_selection(|range| EditOp::Trim { range }),
            Action::LearnNoise => needs_selection(|range| EditOp::LearnNoise { range }),
            Action::Paste => Some(EditOp::Paste { at }),
            Action::Silence => Some(EditOp::Silence { range }),
            Action::Normalize(Target::Peak(db)) => Some(EditOp::Normalize {
                range,
                peak_db: Some(db),
            }),
            Action::Normalize(Target::Loudness(lufs)) => {
                Some(EditOp::NormalizeLoudness { range, lufs })
            }
            Action::RemoveDc => Some(EditOp::RemoveDc { range }),
            Action::Loop(seconds) => Some(EditOp::CrossfadeLoop {
                range,
                fade: frames_in(seconds),
            }),
            Action::ReduceNoise => Some(EditOp::ReduceNoise {
                range,
                amount: self.noise_amount,
            }),
            Action::Reverse => Some(EditOp::Reverse { range }),
            Action::FadeIn => Some(EditOp::FadeIn { range, curve }),
            Action::FadeOut => Some(EditOp::FadeOut { range, curve }),
            Action::Gain(db) => Some(EditOp::Gain { range, db }),
            Action::InsertSilence => Some(EditOp::InsertSilence {
                at,
                frames: selected.map_or(frames_in(INSERT_SECONDS), FrameRange::len),
            }),
        };
        let Some(op) = op else {
            self.status = NEED_SELECTION.into();
            cx.notify();
            return;
        };
        self.apply(op, cx);
    }

    fn apply(&mut self, op: EditOp, cx: &mut Context<Self>) {
        let before = self.frames();
        self.run(
            op_name(&op),
            op.changes_audio(),
            move |session| session.apply(&op),
            move |this, (), _| {
                this.follow_edit(&op, before);
                this.status = op_name(&op).into();
            },
            cx,
        );
    }

    /// Moves the selection, cursor and view to where `op` left the audio.
    fn follow_edit(&mut self, op: &EditOp, before: usize) {
        let after = self.frames();
        match *op {
            EditOp::Cut { range } | EditOp::Delete { range } => {
                self.selection = None;
                self.cursor = range.start;
            }
            EditOp::Trim { .. } => {
                self.selection = None;
                self.cursor = 0;
                self.view_start = 0;
                self.view_frames = after;
            }
            EditOp::Paste { at } | EditOp::InsertSilence { at, .. } => {
                self.select_inserted(at, after.saturating_sub(before));
            }
            EditOp::CrossfadeLoop { range, .. } => {
                let shorter = before.saturating_sub(after);
                self.selection = Some(FrameRange::new(range.start, range.end - shorter));
            }
            _ => {}
        }
        if op.changes_audio() {
            self.saved = None;
        }
    }

    fn select_inserted(&mut self, at: usize, frames: usize) {
        self.selection = (frames > 0).then(|| FrameRange::new(at, at + frames));
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        self.step(UNDO.1, EditSession::undo, cx);
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        self.step(REDO.1, EditSession::redo, cx);
    }

    fn step(
        &mut self,
        name: &'static str,
        step: fn(&mut EditSession) -> Result<(), AudioEditError>,
        cx: &mut Context<Self>,
    ) {
        self.run(
            name,
            true,
            step,
            move |this, (), _| {
                this.saved = None;
                this.selection = None;
                this.status = name.into();
            },
            cx,
        );
    }

    /// Keeps the view, cursor and selection inside the audio.
    fn keep_inside(&mut self) {
        let frames = self.frames();
        self.cursor = self.cursor.min(frames);
        self.selection = self
            .selection
            .map(|range| FrameRange::new(range.start.min(frames), range.end.min(frames)))
            .filter(|range| !range.is_empty());
        self.view_frames = self
            .view_frames
            .clamp(MIN_VIEW_FRAMES, frames.max(MIN_VIEW_FRAMES));
        self.view_start = self.view_start.min(frames.saturating_sub(self.view_frames));
    }

    /// Moves a finished selection or cursor to zero crossings when snapping
    /// is on.
    pub(super) fn snap_selection(&mut self) {
        let Some(session) = self.session.as_ref().filter(|_| self.snap) else {
            return;
        };
        self.selection = self.selection.map(|range| session.doc().snap_range(range));
        self.cursor = self.selection.map_or_else(
            || session.doc().zero_crossing(self.cursor),
            |range| range.start,
        );
    }

    pub(super) fn select_all(&mut self, cx: &mut Context<Self>) {
        let all = self.whole();
        self.selection = (!all.is_empty()).then_some(all);
        cx.notify();
    }

    /// Zooms around the middle of the view; a factor below 1 zooms in.
    pub(super) fn zoom(&mut self, factor: f64, cx: &mut Context<Self>) {
        let frames = self.frames().max(MIN_VIEW_FRAMES);
        let middle = self.view_start + self.view_frames / 2;
        let wanted = (self.view_frames as f64 * factor).round() as usize;
        self.view_frames = wanted.clamp(MIN_VIEW_FRAMES, frames);
        self.view_start = middle
            .saturating_sub(self.view_frames / 2)
            .min(frames - self.view_frames);
        cx.notify();
    }

    pub(super) fn zoom_fit(&mut self, cx: &mut Context<Self>) {
        self.view_start = 0;
        self.view_frames = self.frames().max(MIN_VIEW_FRAMES);
        cx.notify();
    }

    /// Scrolls by `views` view widths; negative goes earlier.
    pub(super) fn scroll(&mut self, views: f32, cx: &mut Context<Self>) {
        let frames = self.frames().max(MIN_VIEW_FRAMES);
        let shift = (f64::from(views) * self.view_frames as f64).round() as i64;
        let start = (self.view_start as i64 + shift).max(0) as usize;
        self.view_start = start.min(frames.saturating_sub(self.view_frames));
        cx.notify();
    }

    /// Fills the view with the selection.
    pub(super) fn zoom_selection(&mut self, cx: &mut Context<Self>) {
        let Some(range) = self.selection else {
            return;
        };
        self.view_start = range.start;
        self.view_frames = range.len();
        self.keep_inside();
        cx.notify();
    }

    /// Asks the workspace to start or stop recording.
    pub(super) fn toggle_recording(&mut self, cx: &mut Context<Self>) {
        cx.emit(AudioEditorEvent::ToggleRecording);
    }

    /// The workspace started recording, or could not.
    pub fn recording_started(&mut self, started: Result<(), String>, cx: &mut Context<Self>) {
        self.recording = started.is_ok();
        self.status = match started {
            Ok(()) => RECORDING.into(),
            Err(error) => format!("{RECORD_FAILED}: {error}").into(),
        };
        cx.notify();
    }

    /// Takes a finished recording: it is inserted at the cursor of the open
    /// audio, or opened when there is none.
    pub fn recording_finished(
        &mut self,
        take: Result<Option<PathBuf>, String>,
        cx: &mut Context<Self>,
    ) {
        self.recording = false;
        match take {
            Ok(Some(path)) => self.insert_take(path, cx),
            Ok(None) => self.status = NOTHING_RECORDED.into(),
            Err(error) => self.status = format!("{RECORD_FAILED}: {error}").into(),
        }
        cx.notify();
    }

    fn insert_take(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let Some(file) = &self.file else {
            self.load(path, None, cx);
            return;
        };
        if self.session.is_none() {
            self.status = format!("{TAKE_KEPT} {}", path.display()).into();
            return;
        }
        let rate = file.sample_rate;
        let at = self.selection.map_or(self.cursor, |range| range.start);
        self.run(
            RECORD.1,
            true,
            move |session| {
                let take: AudioDoc = load_audio_at(&path, rate)?;
                let frames = take.frames();
                session.insert(take, at)?;
                Ok(frames)
            },
            move |this, frames, _| {
                this.saved = None;
                this.select_inserted(at, frames);
                this.status = INSERTED.into();
            },
            cx,
        );
    }

    /// The folder edited samples go to: `Samples` beside the project, or in
    /// the config folder while the project has no file.
    fn samples_folder(cx: &Context<Self>) -> Result<PathBuf, studio_utils::paths::PathsError> {
        let project = AppState::global(cx).project.read(cx);
        let folder = match project.path().and_then(Path::parent) {
            Some(folder) => folder.to_path_buf(),
            None => studio_utils::paths::config_dir()?,
        };
        Ok(folder.join(SAMPLES_DIR))
    }

    /// Writes the audio to a new file in the samples folder, or reuses the
    /// file it was last saved to, then runs `done` with its path.
    fn write_copy(
        &mut self,
        name: &str,
        done: impl FnOnce(&mut Self, &Path, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) {
        let folder = match Self::samples_folder(cx) {
            Ok(folder) => folder,
            Err(error) => {
                self.status = format!("{SAVE_FAILED}: {error}").into();
                cx.notify();
                return;
            }
        };
        let saved = self.saved.clone();
        self.run(
            name,
            false,
            move |session| {
                if let Some(path) = saved {
                    return Ok(path);
                }
                std::fs::create_dir_all(&folder).map_err(studio_media::MediaError::from)?;
                let source = session.source().unwrap_or(Path::new(UNTITLED));
                let path = unused_output(&folder, source)?;
                session.save_as(&path, false)?;
                Ok(path)
            },
            move |this, path: PathBuf, cx| {
                done(this, &path, cx);
                this.saved = Some(path);
            },
            cx,
        );
    }

    /// Saves a copy with the project's samples and points the clip or
    /// channel the audio came from at it, as one undo step.
    pub(super) fn save_to_project(&mut self, cx: &mut Context<Self>) {
        self.write_copy(
            SAVE_TO_PROJECT.1,
            |this, path, cx| {
                let mut status = format!("{SAVED} {}", file_name(path));
                if let (Some(target), Some(file)) = (this.target, &this.file) {
                    let source = SampleSource {
                        path,
                        frames: file.frames,
                        sample_rate: file.sample_rate,
                    };
                    let project = AppState::global(cx).project.clone();
                    let replaced = project.update(cx, |store, cx| {
                        store.replace_sample(target, source, REPLACE_LABEL, cx)
                    });
                    status = match (replaced, target) {
                        (Ok(()), SampleTarget::Clip(_)) => format!("{status} {UPDATED_CLIP}"),
                        (Ok(()), SampleTarget::Channel(_)) => format!("{status} {UPDATED_CHANNEL}"),
                        (Err(error), _) => format!("{status}. {error}"),
                    };
                }
                this.status = status.into();
            },
            cx,
        );
    }

    /// Asks for a file name, then writes the audio there. Choosing the
    /// original file replaces it; the system dialog asks before that.
    pub(super) fn save_as(&mut self, cx: &mut Context<Self>) {
        let Some(file) = self.file.as_ref().filter(|_| self.session.is_some()) else {
            return;
        };
        let source = file.source.clone().unwrap_or_else(|| UNTITLED.into());
        let folder = source.parent().map(Path::to_path_buf).unwrap_or_default();
        let name = unused_output(&folder, &source)
            .map_or_else(|_| file_name(&source), |path| file_name(&path));
        let picked = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| this.write_to(path, cx));
        })
        .detach();
    }

    /// Writes the audio to a file the user chose.
    pub(super) fn write_to(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        let output = path.clone();
        self.run(
            SAVE_AS.1,
            false,
            move |session| session.save_as(&output, true),
            move |this, _, cx| {
                let replaced = this
                    .file
                    .as_ref()
                    .is_some_and(|file| file.source.as_deref() == Some(path.as_path()));
                let label = if replaced { REPLACED } else { SAVED };
                this.status = format!("{label} {}", file_name(&path)).into();
                let samples = AppState::global(cx).samples.clone();
                samples.update(cx, |samples, cx| samples.reload_file(&path, cx));
                this.saved = Some(path);
            },
            cx,
        );
    }

    /// Writes the audio to a new file with the project's samples (or reuses
    /// the file just saved) and places it on the playlist at the playhead.
    pub(super) fn send_to_playlist(&mut self, cx: &mut Context<Self>) {
        self.write_copy(
            SEND.1,
            |this, path, cx| {
                let Some(file) = &this.file else {
                    return;
                };
                let (frames, rate) = (file.frames, file.sample_rate);
                let app = AppState::global(cx);
                let start = app.engine.read(cx).state().playhead;
                let project = app.project.clone();
                let placed = project.update(cx, |store, cx| {
                    store.place_audio_file(path, frames, rate, start, SEND_LABEL, cx)
                });
                this.status = match placed {
                    Some(_) => format!("{SENT} {}", file_name(path)).into(),
                    None => NO_TRACK.into(),
                };
            },
            cx,
        );
    }
}

/// The name of an edit in the status line.
fn op_name(op: &EditOp) -> &'static str {
    match op {
        EditOp::Cut { .. } => CUT.1,
        EditOp::Copy { .. } => COPY.1,
        EditOp::Paste { .. } => PASTE.1,
        EditOp::Delete { .. } => DELETE.1,
        EditOp::Trim { .. } => TRIM.1,
        EditOp::Silence { .. } => SILENCE.1,
        EditOp::Normalize { .. } | EditOp::NormalizeLoudness { .. } => NORMALIZE.1,
        EditOp::RemoveDc { .. } => REMOVE_DC.1,
        EditOp::CrossfadeLoop { .. } => LOOP.2,
        EditOp::LearnNoise { .. } => LEARN_NOISE.1,
        EditOp::ReduceNoise { .. } => REDUCE_NOISE.1,
        EditOp::Reverse { .. } => REVERSE.1,
        EditOp::FadeIn { .. } => FADE_IN.1,
        EditOp::FadeOut { .. } => FADE_OUT.1,
        EditOp::Gain { db, .. } if *db >= 0.0 => GAIN_UP.1,
        EditOp::Gain { .. } => GAIN_DOWN.1,
        EditOp::InsertSilence { .. } => INSERT_SILENCE.1,
        EditOp::Isolate { .. } => ISOLATE,
    }
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
