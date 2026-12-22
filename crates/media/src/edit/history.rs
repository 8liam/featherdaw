//! An open file with its clipboard, undo and redo.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use super::config::{HISTORY_SAMPLE_BUDGET, HISTORY_STEPS};
use super::error::AudioEditError;
use super::file::{load_audio, save_wav};
use super::ops::{apply_op, slice};
use super::types::{AudioDoc, EditMemory, EditOp, EditReport, FrameRange};

/// Audio being edited. Each edit keeps the frames it changed as they were,
/// so undo and redo are exact.
#[derive(Debug, Clone)]
pub struct EditSession {
    doc: AudioDoc,
    source: Option<PathBuf>,
    memory: EditMemory,
    undo: VecDeque<Patch>,
    redo: Vec<Patch>,
    dirty: bool,
}

/// One undo or redo step: `planes` go back in place of the `replaces`
/// frames from `start`.
#[derive(Debug, Clone)]
struct Patch {
    start: usize,
    replaces: usize,
    planes: Vec<Vec<f32>>,
}

impl Patch {
    /// The frames `op` will change, copied before it runs. `replaces` is
    /// set once the op's result has a length.
    fn before(doc: &AudioDoc, op: &EditOp) -> Self {
        let range = touched(doc, op);
        Self {
            start: range.start,
            replaces: 0,
            planes: slice(doc, range).planes,
        }
    }

    fn frames(&self) -> usize {
        self.planes.first().map_or(0, Vec::len)
    }

    fn samples(&self) -> usize {
        self.frames() * self.planes.len()
    }

    /// Puts the frames back. The patch then holds what they replaced, so
    /// swapping again reverts it.
    fn swap(&mut self, doc: &mut AudioDoc) {
        let held = self.frames();
        let replaced = self.start..self.start + self.replaces;
        for (plane, frames) in doc.planes.iter_mut().zip(&mut self.planes) {
            if held == self.replaces {
                if let Some(part) = plane.get_mut(replaced.clone()) {
                    part.swap_with_slice(frames);
                }
            } else {
                *frames = plane
                    .splice(replaced.clone(), std::mem::take(frames))
                    .collect();
            }
        }
        self.replaces = held;
    }
}

/// The frames an op may change, as they are before it.
fn touched(doc: &AudioDoc, op: &EditOp) -> FrameRange {
    match *op {
        EditOp::Copy { .. } | EditOp::LearnNoise { .. } => FrameRange::new(0, 0),
        EditOp::Paste { at } | EditOp::InsertSilence { at, .. } => FrameRange::new(at, at),
        EditOp::Trim { .. } => doc.all(),
        EditOp::Cut { range }
        | EditOp::Delete { range }
        | EditOp::Silence { range }
        | EditOp::Normalize { range, .. }
        | EditOp::NormalizeLoudness { range, .. }
        | EditOp::RemoveDc { range }
        | EditOp::CrossfadeLoop { range, .. }
        | EditOp::ReduceNoise { range, .. }
        | EditOp::Reverse { range }
        | EditOp::Isolate { range, .. }
        | EditOp::FadeIn { range, .. }
        | EditOp::FadeOut { range, .. }
        | EditOp::Gain { range, .. } => range,
    }
}

impl EditSession {
    /// A session over `doc`, read from `source` if it came from a file.
    pub fn new(doc: AudioDoc, source: Option<PathBuf>) -> Self {
        Self {
            doc,
            source,
            memory: EditMemory::default(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            dirty: false,
        }
    }

    /// Decodes `path` at its own sample rate.
    pub fn open(path: &Path) -> Result<Self, AudioEditError> {
        Ok(Self::new(load_audio(path)?, Some(path.to_path_buf())))
    }

    /// The audio now.
    pub fn doc(&self) -> &AudioDoc {
        &self.doc
    }

    /// The file the audio came from.
    pub fn source(&self) -> Option<&Path> {
        self.source.as_deref()
    }

    /// Whether there are edits not saved yet.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Whether something was cut or copied.
    pub fn has_clipboard(&self) -> bool {
        self.memory.clipboard.is_some()
    }

    /// Whether `undo` would do something.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether `redo` would do something.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Whether a noise profile was learned.
    pub fn has_noise_profile(&self) -> bool {
        self.memory.noise.is_some()
    }

    /// Applies one edit as one undo step. Copy and learning noise record no
    /// step. A new step drops the redo steps.
    pub fn apply(&mut self, op: &EditOp) -> Result<(), AudioEditError> {
        if !op.changes_audio() {
            return apply_op(&mut self.doc, &mut self.memory, op);
        }
        let mut step = Patch::before(&self.doc, op);
        let before = self.doc.frames();
        apply_op(&mut self.doc, &mut self.memory, op)?;
        step.replaces = (step.frames() + self.doc.frames()).saturating_sub(before);
        self.undo.push_back(step);
        self.redo.clear();
        self.trim_history();
        self.dirty = true;
        Ok(())
    }

    /// Inserts `clip` at a frame as one undo step, keeping the clipboard.
    pub fn insert(&mut self, clip: AudioDoc, at: usize) -> Result<(), AudioEditError> {
        let kept = self.memory.clipboard.replace(clip);
        let inserted = self.apply(&EditOp::Paste { at });
        self.memory.clipboard = kept;
        inserted
    }

    /// Goes back one step.
    pub fn undo(&mut self) -> Result<(), AudioEditError> {
        let mut step = self
            .undo
            .pop_back()
            .ok_or(AudioEditError::NoHistory("undo"))?;
        step.swap(&mut self.doc);
        self.redo.push(step);
        self.dirty = true;
        Ok(())
    }

    /// Goes forward one undone step.
    pub fn redo(&mut self) -> Result<(), AudioEditError> {
        let mut step = self.redo.pop().ok_or(AudioEditError::NoHistory("redo"))?;
        step.swap(&mut self.doc);
        self.undo.push_back(step);
        self.dirty = true;
        Ok(())
    }

    /// Writes the audio to `output` as a new WAV file. Replacing the source
    /// file needs `overwrite`.
    pub fn save_as(
        &mut self,
        output: &Path,
        overwrite: bool,
    ) -> Result<EditReport, AudioEditError> {
        super::file::check_output(self.source.as_deref(), output, overwrite)?;
        save_wav(&self.doc, output)?;
        self.dirty = false;
        Ok(self.doc.report())
    }

    /// Samples all undo and redo steps hold together.
    pub fn history_samples(&self) -> usize {
        self.undo.iter().chain(&self.redo).map(Patch::samples).sum()
    }

    /// Drops the oldest steps past the step limit or the sample budget.
    fn trim_history(&mut self) {
        while self.undo.len() > HISTORY_STEPS
            || (self.undo.len() > 1 && self.history_samples() > HISTORY_SAMPLE_BUDGET)
        {
            self.undo.pop_front();
        }
    }
}
