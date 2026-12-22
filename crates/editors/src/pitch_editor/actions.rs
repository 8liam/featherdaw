//! Opening a file and editing its notes.

use std::path::Path;
use std::sync::Arc;

use gpui::{Context, KeyBinding};
use studio_core::{clip_file, keep_pitch_edit};
use studio_media::pitch::{
    NoteChange, PitchDoc, PitchError, PitchSettings, clip_voice, open_voice,
};
use studio_state::{AppState, ChangeScope, PitchSource, ProjectEvent};

use super::config::*;
use super::types::{PitchEditor, View, Voice};
use super::voice::{change_notes, octave_notes, step_notes};

gpui::actions!(
    PitchEditor,
    [Undo, Redo, SelectAll, Up, Down, OctaveUp, OctaveDown]
);

/// The editor's bindings, in its focus context outside text inputs.
pub fn key_bindings() -> Vec<KeyBinding> {
    let context = format!("{KEY_CONTEXT} && !Input && !Control");
    let context = Some(context.as_str());
    vec![
        KeyBinding::new(UNDO_KEY, Undo, context),
        KeyBinding::new(REDO_KEY, Redo, context),
        KeyBinding::new(SELECT_ALL_KEY, SelectAll, context),
        KeyBinding::new(UP_KEY, Up, context),
        KeyBinding::new(DOWN_KEY, Down, context),
        KeyBinding::new(OCTAVE_UP_KEY, OctaveUp, context),
        KeyBinding::new(OCTAVE_DOWN_KEY, OctaveDown, context),
    ]
}

impl PitchEditor {
    /// Opens `source`, finding its notes off the main thread. A later
    /// request wins over one still running.
    pub(super) fn load(&mut self, source: PitchSource, cx: &mut Context<Self>) {
        let request = self.request;
        self.status = format!("{LOADING} {}...", file_name(&source.path)).into();
        cx.notify();
        let path = source.path.clone();
        let project = AppState::global(cx).project.read(cx).project();
        let saved = source
            .clip
            .and_then(|clip| clip_voice(project, clip).ok())
            .filter(|(recording, _)| *recording == path)
            .and_then(|(_, saved)| saved);
        let task = cx
            .background_executor()
            .spawn(async move { open_voice(&path) });
        cx.spawn(async move |this, cx| {
            let opened = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.request != request {
                    return;
                }
                match opened {
                    Ok((audio, doc)) => {
                        let PitchSource { path, clip } = source;
                        let mut voice = Voice::new(path, clip, Arc::new(audio), doc);
                        let restored = voice.adopt(saved.as_ref());
                        voice.undo.clear();
                        this.show(voice);
                        if restored.is_err() {
                            this.status = SAVED_NOT_FITTING.into();
                        }
                    }
                    Err(error) => {
                        let name = file_name(&source.path);
                        this.status = format!("{OPEN_FAILED} {name}: {error}").into();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows a newly opened voice with all its notes in view.
    pub(super) fn show(&mut self, voice: Voice) {
        let notes = &voice.doc.notes;
        let (low, high) = notes
            .iter()
            .fold((f32::MAX, f32::MIN), |(low, high), note| {
                (low.min(note.center), high.max(note.center))
            });
        let middle = if notes.is_empty() {
            MIDDLE_KEY
        } else {
            (low + high) / 2.0
        };
        let height = f32::from(self.grid.get().size.height);
        let rows = if height > 0.0 {
            height / ROW_HEIGHT
        } else {
            ROWS_SHOWN
        };
        self.view = View {
            start: 0.0,
            frames: voice.doc.out_frames().max(1) as f64,
            top: middle + rows / 2.0,
            row: ROW_HEIGHT,
        };
        self.status = if notes.is_empty() { NO_NOTES } else { HELP }.into();
        self.selection.clear();
        self.drag = None;
        self.voice = Some(voice);
    }

    /// Saves the notes with the clip after an edit.
    pub(super) fn keep(&mut self, cx: &mut Context<Self>) {
        let Some(voice) = self.voice.as_mut().filter(|voice| voice.doc != voice.kept) else {
            return;
        };
        let Some(clip) = voice.clip else {
            return;
        };
        voice.kept = voice.doc.clone();
        let store = AppState::global(cx).project.clone();
        let edit = keep_pitch_edit(
            store.read(cx).project(),
            clip,
            &voice.path,
            voice.doc.sheet(),
        );
        if let Some(edit) = edit
            && let Err(error) = store.update(cx, |store, cx| store.apply(edit, cx))
        {
            self.status = format!("{SAVE_FAILED}: {error}").into();
        }
    }

    /// Follows the project: an undo there may bring back other notes, and
    /// another project has other clips.
    pub(super) fn project_changed(&mut self, event: &ProjectEvent, cx: &mut Context<Self>) {
        let Some(voice) = self.voice.as_mut() else {
            return;
        };
        match event {
            ProjectEvent::Loaded => voice.clip = None,
            ProjectEvent::Changed(ChangeScope::Info | ChangeScope::All) if voice.held.is_none() => {
                let Some(clip) = voice.clip else {
                    return;
                };
                let project = AppState::global(cx).project.read(cx).project();
                let saved = match project.pitch_edit(clip) {
                    Some((edit, source)) if source.path == voice.path => Some(&edit.sheet),
                    None if clip_file(project, clip).is_ok_and(|(_, file)| file == voice.path) => {
                        None
                    }
                    _ => return,
                };
                if let Err(error) = voice.adopt(saved) {
                    self.status = error.to_string().into();
                }
                let notes = voice.doc.notes.len();
                self.selection.retain(|index| *index < notes);
                cx.notify();
            }
            _ => {}
        }
    }

    /// Makes `change` to the notes as one undo step, or says why not. The
    /// closure also gets the selection.
    pub(super) fn edit(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut PitchDoc, &std::collections::BTreeSet<usize>) -> Result<(), PitchError>,
    ) -> bool {
        let Some(voice) = self.voice.as_mut() else {
            return false;
        };
        let selection = &self.selection;
        let done = voice.edit(|doc| change(doc, selection));
        self.status = match &done {
            Ok(()) => HELP.into(),
            Err(error) => error.to_string().into(),
        };
        self.keep(cx);
        cx.notify();
        done.is_ok()
    }

    /// Changes the selected notes while a knob turns; `commit` ends the
    /// turn as one undo step.
    pub(super) fn turn_notes(&mut self, change: NoteChange, commit: bool, cx: &mut Context<Self>) {
        let selection = self.selection.clone();
        self.turn(commit, cx, |doc| {
            change_notes(doc, &selection, |_, _| change)
        });
    }

    /// Changes the settings of the file while a knob turns.
    pub(super) fn turn_settings(
        &mut self,
        commit: bool,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut PitchSettings),
    ) {
        self.turn(commit, cx, |doc| {
            let mut settings = doc.settings;
            change(&mut settings);
            doc.set_settings(settings)
        });
    }

    fn turn(
        &mut self,
        commit: bool,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut PitchDoc) -> Result<(), PitchError>,
    ) {
        let Some(voice) = self.voice.as_mut() else {
            return;
        };
        if let Err(error) = voice.drag(change) {
            self.status = error.to_string().into();
        }
        if commit {
            voice.commit();
            self.keep(cx);
        }
        cx.notify();
    }

    pub(super) fn undo(&mut self, cx: &mut Context<Self>) {
        self.step_history(Voice::undo, cx);
    }

    pub(super) fn redo(&mut self, cx: &mut Context<Self>) {
        self.step_history(Voice::redo, cx);
    }

    fn step_history(&mut self, step: fn(&mut Voice) -> bool, cx: &mut Context<Self>) {
        self.drag = None;
        if let Some(voice) = self.voice.as_mut()
            && step(voice)
        {
            let notes = voice.doc.notes.len();
            self.selection.retain(|index| *index < notes);
            self.keep(cx);
            cx.notify();
        }
    }

    pub(super) fn select_all(&mut self, cx: &mut Context<Self>) {
        let notes = self.voice.as_ref().map_or(0, |v| v.doc.notes.len());
        self.selection = (0..notes).collect();
        cx.notify();
    }

    pub(super) fn step(&mut self, up: bool, cx: &mut Context<Self>) {
        self.edit(cx, |doc, notes| step_notes(doc, notes, up));
    }

    pub(super) fn octave(&mut self, up: bool, cx: &mut Context<Self>) {
        self.edit(cx, |doc, notes| octave_notes(doc, notes, up));
    }

    /// Cuts the selected note at `frame`, or in half.
    pub(super) fn split(&mut self, index: usize, frame: Option<usize>, cx: &mut Context<Self>) {
        let done = self.edit(cx, |doc, _| {
            let half = doc
                .notes
                .get(index)
                .map_or(0, |note| (note.out_start + note.out_end) / 2);
            doc.split(index, frame.unwrap_or(half))
        });
        if done {
            self.selection = [index, index + 1].into();
        }
    }

    /// Joins the selected notes, and one selected note with the next.
    pub(super) fn join(&mut self, cx: &mut Context<Self>) {
        let (Some(&first), Some(&last)) = (self.selection.first(), self.selection.last()) else {
            return;
        };
        let joins = (last - first).max(1);
        let done = self.edit(cx, |doc, _| (0..joins).try_for_each(|_| doc.join(first)));
        if done {
            self.selection = [first].into();
        }
    }

    pub(super) fn reset(&mut self, cx: &mut Context<Self>) {
        self.edit(cx, |doc, notes| {
            notes.iter().try_for_each(|index| doc.reset(*index))
        });
    }
}

pub(super) fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}
