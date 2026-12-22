//! What comes out of the editor: playback, a new WAV and a pattern.

use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui::Context;
use studio_core::{
    ClipId, Edit, EditLabel, PitchSheet, SampleBuffer, heard_pattern, swap_clip_file,
};
use studio_media::edit::{AudioDoc, EditReport};
use studio_media::pitch::{PitchDoc, free_output, render, save_render};
use studio_state::AppState;

use super::actions::file_name;
use super::config::*;
use super::types::PitchEditor;

impl PitchEditor {
    /// Plays the result: the selected notes, or everything from the start of
    /// the view.
    pub(super) fn listen(&mut self, cx: &mut Context<Self>) {
        let Some(voice) = self.voice.as_ref().filter(|_| !self.busy) else {
            return;
        };
        let doc = &voice.doc;
        let chosen = |index: &usize| doc.notes.get(*index);
        let first = self.selection.first().and_then(chosen);
        let last = self.selection.last().and_then(chosen);
        let part = match (first, last) {
            (Some(first), Some(last)) => first.out_start..last.out_end,
            _ => self.view.start as usize..doc.out_frames(),
        };
        let (audio, doc) = (voice.audio.clone(), doc.clone());
        self.busy = true;
        self.status = RENDERING.into();
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { part_of(&render(&audio, &doc), part) });
        cx.spawn(async move |this, cx| {
            let buffer = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                this.status = if buffer.frames == 0 {
                    NOTHING_TO_LISTEN.into()
                } else {
                    let samples = AppState::global(cx).samples.clone();
                    samples.update(cx, |samples, cx| {
                        samples.preview_buffer(Arc::new(buffer), cx);
                    });
                    HELP.into()
                };
                cx.notify();
            });
        })
        .detach();
    }

    /// Writes the result to a new WAV off the main thread, then points the
    /// clip at it, or places it on the playlist when a file was opened on
    /// its own. The file goes into the project's Rendered folder, or beside
    /// the source while the project has no file.
    pub(super) fn render_to_project(&mut self, cx: &mut Context<Self>) {
        let Some(voice) = self.voice.as_ref().filter(|_| !self.busy) else {
            return;
        };
        let folder = AppState::global(cx)
            .project
            .read(cx)
            .rendered_dir()
            .or_else(|| voice.path.parent().map(Path::to_path_buf))
            .unwrap_or_default();
        let (audio, doc, source) = (voice.audio.clone(), voice.doc.clone(), voice.path.clone());
        let clip = voice.clip;
        let (from, rendered) = (source.clone(), doc.clone());
        self.busy = true;
        self.status = RENDERING.into();
        cx.notify();
        let task = cx
            .background_executor()
            .spawn(async move { write(&audio, &doc, &source, &folder) });
        cx.spawn(async move |this, cx| {
            let written = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                // Edits made while the render ran are saved after it.
                if let Some(voice) = this.voice.as_mut()
                    && voice.clip == clip
                    && voice.path == from
                {
                    voice.kept = rendered.clone();
                }
                this.status = match written {
                    Ok((path, report)) => match clip {
                        Some(clip) => swap(clip, &path, &from, rendered.sheet(), cx),
                        None => place(&path, report, cx),
                    },
                    Err(error) => format!("{RENDER_FAILED}: {error}"),
                }
                .into();
                this.keep(cx);
                cx.notify();
            });
        })
        .detach();
    }

    /// Writes the notes to a new pattern on a new synth channel, and shows
    /// that pattern in the channel rack and piano roll.
    pub(super) fn export_pattern(&mut self, cx: &mut Context<Self>) {
        let Some(voice) = self.voice.as_ref() else {
            return;
        };
        let name = voice
            .path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        let rate = voice.doc.track.sample_rate;
        let (heard, clip) = (voice.doc.sung_notes(), voice.clip);
        let app = AppState::global(cx);
        let (store, workspace) = (app.project.clone(), app.workspace.clone());
        let written = store.update(cx, |store, cx| {
            let built = store
                .plan_with(|project| heard_pattern(project, &name, clip, rate, &heard, None))?;
            store.apply(batch(NOTES_LABEL, built.edits), cx)?;
            Ok::<_, studio_state::StateError>((built.pattern, built.channel, built.notes))
        });
        self.status = match written {
            Ok((pattern, channel, notes)) => {
                workspace.update(cx, |state, cx| {
                    state.set_current_pattern(pattern, cx);
                    state.select_channel(channel, cx);
                });
                format!("{notes} notes written to the pattern \"{name}\"")
            }
            Err(error) => format!("{MIDI_FAILED}: {error}"),
        }
        .into();
        cx.notify();
    }
}

fn batch(label: &'static str, edits: Vec<Edit>) -> Edit {
    Edit::Batch {
        label: EditLabel(Cow::Borrowed(label)),
        edits,
    }
}

/// Renders into a new file in `folder`.
fn write(
    audio: &AudioDoc,
    doc: &PitchDoc,
    source: &Path,
    folder: &Path,
) -> Result<(PathBuf, EditReport), String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let output = free_output(folder, source)
        .ok_or_else(|| format!("no free file name in {}", folder.display()))?;
    let report = save_render(audio, doc, source, &output).map_err(|error| error.to_string())?;
    Ok((output, report))
}

/// Makes `clip` play the render, and says how it went. The new file is
/// removed again when the clip is gone.
fn swap(
    clip: ClipId,
    path: &Path,
    source: &Path,
    sheet: PitchSheet,
    cx: &mut Context<PitchEditor>,
) -> String {
    let store = AppState::global(cx).project.clone();
    let swapped = store.update(cx, |store, cx| {
        let (edits, _) =
            store.plan_with(|project| swap_clip_file(project, clip, path, source, sheet))?;
        store.apply(batch(RENDER_LABEL, edits), cx)
    });
    match swapped {
        Ok(()) => format!("{RENDERED} {}", file_name(path)),
        Err(error) => {
            let _ = std::fs::remove_file(path);
            format!("{RENDER_FAILED}: {error}")
        }
    }
}

/// Places the render on the playlist at the playhead.
fn place(path: &Path, report: EditReport, cx: &mut Context<PitchEditor>) -> String {
    let app = AppState::global(cx);
    let start = app.engine.read(cx).state().playhead;
    let store = app.project.clone();
    let placed = store.update(cx, |store, cx| {
        let (frames, rate) = (report.frames, report.sample_rate);
        store.place_audio_file(path, frames, rate, start, RENDER_LABEL, cx)
    });
    let outcome = if placed.is_some() { PLACED } else { NOT_PLACED };
    format!("{outcome} {}", file_name(path))
}

/// The frames `part` of `audio`, for playback.
fn part_of(audio: &AudioDoc, part: std::ops::Range<usize>) -> SampleBuffer {
    let end = part.end.min(audio.frames());
    let part = part.start.min(end)..end;
    AudioDoc {
        sample_rate: audio.sample_rate,
        planes: audio
            .planes
            .iter()
            .map(|plane| plane[part.clone()].to_vec())
            .collect(),
    }
    .to_buffer()
}
