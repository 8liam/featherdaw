//! An open file with its clipboard, undo and redo.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use super::config::{HISTORY_SAMPLE_BUDGET, HISTORY_STEPS};
use super::error::AudioEditError;
use super::file::{load_audio, save_wav};
use super::ops::apply_op;
use super::types::{AudioDoc, EditOp, EditReport};

/// Audio being edited. Each edit keeps a snapshot of the audio before it,
/// so undo and redo are exact.
#[derive(Debug, Clone)]
pub struct EditSession {
    doc: AudioDoc,
    source: Option<PathBuf>,
    clipboard: Option<AudioDoc>,
    undo: VecDeque<AudioDoc>,
    redo: Vec<AudioDoc>,
    dirty: bool,
}

impl EditSession {
    /// A session over `doc`, read from `source` if it came from a file.
    pub fn new(doc: AudioDoc, source: Option<PathBuf>) -> Self {
        Self {
            doc,
            source,
            clipboard: None,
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
        self.clipboard.is_some()
    }

    /// Whether `undo` would do something.
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Whether `redo` would do something.
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Applies one edit as one undo step. Copy changes only the clipboard
    /// and records no step. A new step drops the redo steps.
    pub fn apply(&mut self, op: &EditOp) -> Result<(), AudioEditError> {
        if matches!(op, EditOp::Copy { .. }) {
            return apply_op(&mut self.doc, &mut self.clipboard, op);
        }
        let before = self.doc.clone();
        apply_op(&mut self.doc, &mut self.clipboard, op)?;
        self.undo.push_back(before);
        self.redo.clear();
        self.dirty = true;
        self.trim_history();
        Ok(())
    }

    /// Goes back one step.
    pub fn undo(&mut self) -> Result<(), AudioEditError> {
        let previous = self
            .undo
            .pop_back()
            .ok_or(AudioEditError::NoHistory("undo"))?;
        self.redo.push(std::mem::replace(&mut self.doc, previous));
        self.dirty = true;
        Ok(())
    }

    /// Goes forward one undone step.
    pub fn redo(&mut self) -> Result<(), AudioEditError> {
        let next = self.redo.pop().ok_or(AudioEditError::NoHistory("redo"))?;
        self.undo.push_back(std::mem::replace(&mut self.doc, next));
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

    /// Drops the oldest steps past the step limit or the sample budget.
    fn trim_history(&mut self) {
        let held = |session: &Self| {
            session
                .undo
                .iter()
                .chain(&session.redo)
                .map(AudioDoc::samples)
                .sum::<usize>()
        };
        while self.undo.len() > HISTORY_STEPS
            || (self.undo.len() > 1 && held(self) > HISTORY_SAMPLE_BUDGET)
        {
            self.undo.pop_front();
        }
    }
}
