//! Results of planning and applying commands.

use std::collections::HashMap;
use std::path::PathBuf;

use studio_core::{Edit, EditLabel};
use studio_media::AudioFileInfo;

use crate::view::Response;

/// A command turned into one model edit, not yet applied. Ids it needs are
/// already allocated from the project's counter.
#[derive(Debug, Clone, PartialEq)]
pub struct Planned {
    /// One `Edit::Batch` labelled after the command. Apply it through the
    /// app's edit path so it becomes one undo step.
    pub edit: Edit,
    /// What to tell the client once the edit is applied.
    pub response: Response,
}

/// Audio files probed ahead of `apply_probed`, by path. A path that is
/// missing is probed when the command runs.
pub type AudioProbes = HashMap<PathBuf, AudioFileInfo>;

/// How to undo an applied command, ready for `History::record`.
#[derive(Debug, Clone, PartialEq)]
pub struct UndoStep {
    /// Text shown as "Undo: <label>".
    pub label: EditLabel,
    /// The edit that restores the project.
    pub inverse: Edit,
}

/// A command that was applied.
#[derive(Debug, Clone, PartialEq)]
pub struct Applied {
    /// What to tell the client.
    pub response: Response,
    /// How to undo it; `None` when nothing changed.
    pub undo: Option<UndoStep>,
}

/// Edits and the response built for one command.
pub(super) struct Built {
    pub(super) edits: Vec<Edit>,
    pub(super) response: Response,
}

impl Built {
    pub(super) fn new(edits: Vec<Edit>, response: Response) -> Self {
        Self { edits, response }
    }

    pub(super) fn done(edits: Vec<Edit>) -> Self {
        Self::new(edits, Response::Done)
    }
}
