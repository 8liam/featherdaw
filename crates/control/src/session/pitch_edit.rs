//! Note-by-note pitch editing, shared by the headless session and the app.
//!
//! `PitchJob::plan` reads the project, `run` does the slow work without it,
//! and `PitchResult::finish` applies the outcome as one undo step.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use studio_core::{
    Edit, EditError, EditLabel, HeardNote, PitchSheet, Project, Scale, heard_pattern,
    swap_clip_file,
};
use studio_media::edit::EditReport;
use studio_media::pitch::{
    NoteChange, PitchDoc, PitchError, PitchSettings, clip_voice, free_output, open_voice,
    save_render,
};

use super::specs::render_dir;
use super::types::{PitchEditSpec, PitchOpSpec, PitchSpec};
use crate::apply::{Applied, apply_edit, check_sample_path, scale_kind};
use crate::config::{PITCH_NOTES_LABEL, PITCH_RENDER_LABEL};
use crate::error::{ControlError, Invalid};
use crate::hints::explain;
use crate::view::{PitchNoteView, Response};

/// A checked pitch request with its paths resolved.
#[derive(Debug, Clone)]
pub struct PitchJob {
    spec: PitchSpec,
    source: PathBuf,
    /// Note edits saved with the clip, which the new edits add to.
    saved: Option<PitchSheet>,
    /// Folder of the render; `None` for the other operations.
    dir: Option<PathBuf>,
}

/// What a pitch request found or wrote.
#[derive(Debug, Clone)]
pub struct PitchResult {
    spec: PitchSpec,
    source: PathBuf,
    doc: PitchDoc,
    rendered: Option<(PathBuf, EditReport)>,
}

impl PitchJob {
    /// Resolves the source and the output folder of `spec` against the open
    /// project.
    pub fn plan(
        project: &Project,
        project_path: Option<&Path>,
        spec: PitchSpec,
    ) -> Result<Self, ControlError> {
        let (source, saved) = match (spec.clip, &spec.source) {
            (Some(clip), None) => {
                clip_voice(project, clip).map_err(|error| explain(project, error.into()))?
            }
            (None, Some(source)) => (source.clone(), None),
            _ => return Err(Invalid::PitchSource.into()),
        };
        check_sample_path(&source)?;
        let dir = match spec.op {
            PitchOpSpec::Render => Some(render_dir(spec.dir.as_ref(), project_path)?),
            PitchOpSpec::Detect | PitchOpSpec::ToMidi => None,
        };
        Ok(Self {
            spec,
            source,
            saved,
            dir,
        })
    }

    /// Detects the notes, applies the edits and writes the render when one
    /// is asked for. Slow: run it off the UI thread.
    pub fn run(self) -> Result<PitchResult, ControlError> {
        let (audio, mut doc) = open_voice(&self.source)?;
        // Notes that no longer fit the recording are left out: the answer
        // then lists the notes as detected, which the edits count from.
        let saved = self
            .saved
            .as_ref()
            .is_some_and(|sheet| doc.restore(sheet).is_ok());
        edit(&mut doc, &self.spec)?;
        let rendered = match &self.dir {
            None => None,
            // With saved edits, a clean render takes them all back.
            Some(_) if !saved && !doc.is_edited() => return Err(Invalid::NoPitchEdits.into()),
            Some(dir) => {
                let io = |source| ControlError::Io {
                    path: dir.clone(),
                    source,
                };
                std::fs::create_dir_all(dir).map_err(io)?;
                let output = free_output(dir, &self.source)
                    .ok_or_else(|| io(std::io::ErrorKind::AlreadyExists.into()))?;
                let report = save_render(&audio, &doc, &self.source, &output)?;
                Some((output, report))
            }
        };
        Ok(PitchResult {
            spec: self.spec,
            source: self.source,
            doc,
            rendered,
        })
    }
}

impl PitchResult {
    /// Points the clip at the render, or adds the pattern. On error the
    /// project is unchanged; call `discard` then.
    pub fn finish(&self, project: &mut Project) -> Result<Applied, ControlError> {
        let ids = project.id_counter();
        self.place(project).map_err(|error| {
            project.restore_id_counter(ids);
            explain(project, error)
        })
    }

    fn place(&self, project: &mut Project) -> Result<Applied, ControlError> {
        let (mut channel, mut pattern, mut midi_notes) = (None, None, None);
        let (label, edits) = match (&self.rendered, self.spec.clip, self.spec.op) {
            (Some((path, _)), Some(clip), _) => {
                let (edits, played) =
                    swap_clip_file(project, clip, path, &self.source, self.doc.sheet())?;
                channel = Some(played);
                (PITCH_RENDER_LABEL, edits)
            }
            (_, clip, PitchOpSpec::ToMidi) => {
                let built = self.pattern(project, clip)?;
                channel = Some(built.channel);
                pattern = Some(built.pattern);
                midi_notes = Some(built.notes);
                (PITCH_NOTES_LABEL, built.edits)
            }
            _ => (PITCH_RENDER_LABEL, Vec::new()),
        };
        let undo = apply_edit(
            project,
            Edit::Batch {
                label: EditLabel(Cow::Borrowed(label)),
                edits,
            },
        )?;
        let report = self.rendered.as_ref().map(|(_, report)| report);
        Ok(Applied {
            response: Response::Pitch {
                source: self.source.clone(),
                duration_secs: self.seconds(self.doc.out_frames()),
                notes: self.notes(),
                path: self.rendered.as_ref().map(|(path, _)| path.clone()),
                peak: report.map(|report| report.peak),
                clip: self.spec.clip,
                channel,
                pattern,
                midi_notes,
            },
            undo,
        })
    }

    fn pattern(
        &self,
        project: &mut Project,
        clip: Option<studio_core::ClipId>,
    ) -> Result<studio_core::HeardPattern, EditError> {
        let heard: Vec<HeardNote> = self.doc.sung_notes();
        let name = self.spec.name.clone().unwrap_or_else(|| {
            self.source
                .file_stem()
                .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned())
        });
        let rate = self.doc.track.sample_rate;
        heard_pattern(project, &name, clip, rate, &heard, self.spec.channel)
    }

    fn seconds(&self, frames: usize) -> f64 {
        round(frames as f64 / f64::from(self.doc.track.sample_rate.max(1)))
    }

    fn notes(&self) -> Vec<PitchNoteView> {
        let notes = self.doc.notes.iter();
        notes
            .map(|note| PitchNoteView {
                start: self.seconds(note.out_start),
                end: self.seconds(note.out_end),
                sung: round(f64::from(note.center)),
                pitch: round(f64::from(self.doc.target(note))),
            })
            .collect()
    }

    /// Removes the render after `finish` failed. The file was new.
    pub fn discard(&self) {
        if let Some((path, _)) = &self.rendered {
            let _ = std::fs::remove_file(path);
        }
    }
}

/// Rounds to a thousandth: a millisecond, or a tenth of a cent.
fn round(value: f64) -> f64 {
    (value * 1_000.0).round() / 1_000.0
}

/// Applies the settings, then each edit in order.
fn edit(doc: &mut PitchDoc, spec: &PitchSpec) -> Result<(), ControlError> {
    let sung = doc.settings;
    let kind = spec.scale.map_or(sung.scale.kind, scale_kind);
    let root = spec.root.unwrap_or(sung.scale.root);
    if root >= studio_core::KEYS_PER_OCTAVE {
        return Err(Invalid::NoteTool {
            name: "root",
            value: f64::from(root),
            min: 0.0,
            max: f64::from(studio_core::KEYS_PER_OCTAVE - 1),
        }
        .into());
    }
    doc.set_settings(PitchSettings {
        scale: Scale { root, kind },
        correction: spec.correction.unwrap_or(sung.correction),
        transition_ms: spec.transition_ms.unwrap_or(sung.transition_ms),
    })?;
    for (index, change) in spec.edits.iter().enumerate() {
        apply_one(doc, change).map_err(|error| Invalid::PitchEdit {
            index,
            message: error.to_string(),
        })?;
    }
    Ok(())
}

fn apply_one(doc: &mut PitchDoc, edit: &PitchEditSpec) -> Result<(), ControlError> {
    let Some(note) = edit.note else {
        let moves_edges = edit.start.is_some() || edit.end.is_some();
        if edit.split_at.is_some() || edit.join || moves_edges {
            return Err(Invalid::PitchNoteNeeded.into());
        }
        for index in 0..doc.notes.len() {
            change_note(doc, index, edit)?;
        }
        return Ok(());
    };
    if note >= doc.notes.len() {
        return Err(PitchError::NoNote(note, doc.notes.len()).into());
    }
    change_note(doc, note, edit)
}

fn change_note(doc: &mut PitchDoc, index: usize, edit: &PitchEditSpec) -> Result<(), ControlError> {
    let rate = f64::from(doc.track.sample_rate);
    // Negative seconds saturate to the file's start.
    let frame = |seconds: f64| (seconds * rate).round() as usize;
    if edit.reset {
        doc.reset(index)?;
    }
    if edit.join {
        doc.join(index)?;
    }
    if edit.start.is_some() || edit.end.is_some() {
        let note = &doc.notes[index];
        let (start, end) = (
            edit.start.map_or(note.out_start, frame),
            edit.end.map_or(note.out_end, frame),
        );
        doc.stretch(index, start, end)?;
    }
    let shift = match (edit.key, edit.semitones) {
        (Some(_), Some(_)) => return Err(Invalid::PitchTarget.into()),
        (Some(key), None) => Some(key - doc.notes[index].center),
        (None, semitones) => semitones,
    };
    doc.change(
        index,
        NoteChange {
            shift,
            correction: edit.correction,
            drift: edit.drift,
            vibrato: edit.vibrato,
            formant: edit.formant,
            gain_db: edit.gain_db,
        },
    )?;
    if let Some(at) = edit.split_at {
        doc.split(index, frame(at))?;
    }
    Ok(())
}
