//! Edits, history, zoom, saving and sending to the playlist.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::{Context, KeyBinding};
use studio_media::edit::{EditOp, EditSession, FrameRange};
use studio_state::AppState;

use super::config::*;
use super::types::AudioEditor;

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
    Normalize,
    Reverse,
    FadeIn,
    FadeOut,
    Gain(f32),
    InsertSilence,
}

impl AudioEditor {
    /// Opens `path`, decoding it off the main thread.
    pub(super) fn load(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        self.status = format!("{LOADING} {}", file_name(&path)).into();
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { EditSession::open(&path).map_err(|error| (path, error)) });
        cx.spawn(async move |this, cx| {
            let opened = task.await;
            let _ = this.update(cx, |this, cx| {
                match opened {
                    Ok(session) => this.set_session(session),
                    Err((path, error)) => {
                        this.status = format!("{OPEN_FAILED} {}: {error}", file_name(&path)).into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn set_session(&mut self, session: EditSession) {
        self.view_start = 0;
        self.view_frames = session.doc().frames().max(MIN_VIEW_FRAMES);
        self.selection = None;
        self.cursor = 0;
        self.saved = None;
        self.status = session
            .source()
            .map(|path| file_name(path).into())
            .unwrap_or_default();
        self.session = Some(session);
        self.refresh_peaks();
    }

    pub(super) fn refresh_peaks(&mut self) {
        self.peaks = self
            .session
            .as_ref()
            .map(|session| Arc::new(studio_media::compute_peaks(&session.doc().to_buffer())));
    }

    /// Frames in the open audio.
    pub(super) fn frames(&self) -> usize {
        self.session
            .as_ref()
            .map_or(0, |session| session.doc().frames())
    }

    fn whole(&self) -> FrameRange {
        FrameRange::new(0, self.frames())
    }

    /// Turns an action into an op on the selection, the whole file or the
    /// cursor, and applies it.
    pub(super) fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let rate = session.doc().sample_rate;
        let selected = self.selection;
        let or_all = selected.unwrap_or_else(|| self.whole());
        let at = selected.map_or(self.cursor, |range| range.start);
        let needs_selection = |make: fn(FrameRange) -> EditOp| selected.map(make);
        let op = match action {
            Action::Cut => needs_selection(|range| EditOp::Cut { range }),
            Action::Copy => needs_selection(|range| EditOp::Copy { range }),
            Action::Delete => needs_selection(|range| EditOp::Delete { range }),
            Action::Trim => needs_selection(|range| EditOp::Trim { range }),
            Action::Paste => Some(EditOp::Paste { at }),
            Action::Silence => Some(EditOp::Silence { range: or_all }),
            Action::Normalize => Some(EditOp::Normalize {
                range: or_all,
                peak_db: None,
            }),
            Action::Reverse => Some(EditOp::Reverse { range: or_all }),
            Action::FadeIn => Some(EditOp::FadeIn { range: or_all }),
            Action::FadeOut => Some(EditOp::FadeOut { range: or_all }),
            Action::Gain(db) => Some(EditOp::Gain { range: or_all, db }),
            Action::InsertSilence => Some(EditOp::InsertSilence {
                at,
                frames: selected.map_or(
                    (INSERT_SECONDS * f64::from(rate)).round() as usize,
                    FrameRange::len,
                ),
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
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let before = session.doc().frames();
        if let Err(error) = session.apply(&op) {
            self.status = error.to_string().into();
            cx.notify();
            return;
        }
        let after = session.doc().frames();
        match op {
            EditOp::Cut { range } | EditOp::Delete { range } => {
                self.selection = None;
                self.cursor = range.start;
            }
            EditOp::Trim { .. } => {
                self.selection = None;
                self.cursor = 0;
                self.view_start = 0;
                self.view_frames = after.max(MIN_VIEW_FRAMES);
            }
            EditOp::Paste { at } | EditOp::InsertSilence { at, .. } => {
                let added = after.saturating_sub(before);
                self.selection = (added > 0).then(|| FrameRange::new(at, at + added));
            }
            _ => {}
        }
        if !matches!(op, EditOp::Copy { .. }) {
            self.saved = None;
        }
        self.status = SharedStatus::edited(&op);
        self.after_change(cx);
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        self.step(EditSession::undo, cx);
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        self.step(EditSession::redo, cx);
    }

    fn step(
        &mut self,
        step: fn(&mut EditSession) -> Result<(), studio_media::edit::AudioEditError>,
        cx: &mut Context<Self>,
    ) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if let Err(error) = step(session) {
            self.status = error.to_string().into();
            cx.notify();
            return;
        }
        self.saved = None;
        self.selection = None;
        self.after_change(cx);
    }

    /// Keeps the view, cursor and selection inside the audio and redraws.
    fn after_change(&mut self, cx: &mut Context<Self>) {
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
        self.refresh_peaks();
        cx.notify();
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

    /// Asks for a new file name, then writes the audio there. The source is
    /// never replaced.
    pub(super) fn save_as(&mut self, cx: &mut Context<Self>) {
        let Some(source) = self
            .session
            .as_ref()
            .and_then(|s| s.source().map(Path::to_path_buf))
        else {
            return;
        };
        let folder = source.parent().map(Path::to_path_buf).unwrap_or_default();
        let name = format!("{}.{WAV_EXTENSION}", edited_stem(&source));
        let picked = cx.prompt_for_new_path(&folder, Some(&name));
        cx.spawn(async move |this, cx| {
            let Ok(Ok(Some(path))) = picked.await else {
                return;
            };
            let _ = this.update(cx, |this, cx| {
                this.write(&path);
                cx.notify();
            });
        })
        .detach();
    }

    /// Writes the audio to `path`; true when it worked.
    fn write(&mut self, path: &Path) -> bool {
        let Some(session) = self.session.as_mut() else {
            return false;
        };
        match session.save_as(path, false) {
            Ok(_) => {
                self.status = format!("{SAVED} {}", file_name(path)).into();
                self.saved = Some(path.to_path_buf());
                true
            }
            Err(error) => {
                self.status = format!("{SAVE_FAILED}: {error}").into();
                false
            }
        }
    }

    /// Writes the audio to a new file beside the source (or reuses the file
    /// Save as just wrote) and places it on the playlist at the playhead.
    pub(super) fn send_to_playlist(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.session.as_ref() else {
            return;
        };
        let (frames, rate) = (session.doc().frames(), session.doc().sample_rate);
        let path = match self.saved.clone() {
            Some(path) => path,
            None => {
                let Some(path) = session.source().and_then(unused_output) else {
                    return;
                };
                if !self.write(&path) {
                    cx.notify();
                    return;
                }
                path
            }
        };
        let app = AppState::global(cx);
        let start = app.engine.read(cx).state().playhead;
        let project = app.project.clone();
        let placed = project.update(cx, |store, cx| {
            store.place_audio_file(&path, frames, rate, start, SEND_LABEL, cx)
        });
        self.status = match placed {
            Some(_) => format!("{SENT} {}", file_name(&path)).into(),
            None => NO_TRACK.into(),
        };
        cx.notify();
    }
}

/// Status text after an edit.
struct SharedStatus;

impl SharedStatus {
    fn edited(op: &EditOp) -> gpui::SharedString {
        let name = match op {
            EditOp::Cut { .. } => CUT.1,
            EditOp::Copy { .. } => COPY.1,
            EditOp::Paste { .. } => PASTE.1,
            EditOp::Delete { .. } => DELETE.1,
            EditOp::Trim { .. } => TRIM.1,
            EditOp::Silence { .. } => SILENCE.1,
            EditOp::Normalize { .. } => NORMALIZE.1,
            EditOp::Reverse { .. } => REVERSE.1,
            EditOp::FadeIn { .. } => FADE_IN.1,
            EditOp::FadeOut { .. } => FADE_OUT.1,
            EditOp::Gain { db, .. } if *db >= 0.0 => GAIN_UP.1,
            EditOp::Gain { .. } => GAIN_DOWN.1,
            EditOp::InsertSilence { .. } => INSERT_SILENCE.1,
            EditOp::Isolate { .. } => ISOLATE,
        };
        name.into()
    }
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn edited_stem(source: &Path) -> String {
    let stem = source
        .file_stem()
        .unwrap_or(source.as_os_str())
        .to_string_lossy();
    format!("{stem}{EDITED_SUFFIX}")
}

/// `<stem> edit.wav` beside `source`, numbered when taken.
fn unused_output(source: &Path) -> Option<PathBuf> {
    let folder = source.parent()?;
    let stem = edited_stem(source);
    (1..=MAX_NAME_TRIES)
        .map(|n| {
            let name = if n == 1 {
                format!("{stem}.{WAV_EXTENSION}")
            } else {
                format!("{stem} {n}.{WAV_EXTENSION}")
            };
            folder.join(name)
        })
        .find(|path| !path.exists())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outputs_never_reuse_a_taken_name() {
        let dir = tempfile::tempdir().unwrap();
        let source = dir.path().join("Kick.wav");
        std::fs::write(&source, b"x").unwrap();
        let first = unused_output(&source).unwrap();
        assert_eq!(first, dir.path().join("Kick edit.wav"));
        std::fs::write(&first, b"x").unwrap();
        assert_eq!(
            unused_output(&source).unwrap(),
            dir.path().join("Kick edit 2.wav")
        );
    }
}
