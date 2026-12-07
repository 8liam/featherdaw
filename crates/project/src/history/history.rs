//! Recording, undoing and redoing edits.

use studio_core::{Edit, EditLabel, Project};

use crate::error::ProjectError;
use crate::types::History;

impl History {
    /// Remembers how to undo an edit that was just applied.
    pub fn record(&mut self, _label: EditLabel, _inverse: Edit) {
        // STUB(D): push onto the undo stack and clear redo.
    }

    /// Undoes one step and returns its label.
    pub fn undo(&mut self, _project: &mut Project) -> Result<Option<EditLabel>, ProjectError> {
        // STUB(D): apply the stored inverse.
        Ok(None)
    }

    /// Redoes one step and returns its label.
    pub fn redo(&mut self, _project: &mut Project) -> Result<Option<EditLabel>, ProjectError> {
        // STUB(D): reapply from the redo stack.
        Ok(None)
    }

    /// FL's Cmd+Z: redoes if the last action was an undo, otherwise undoes.
    pub fn undo_toggle(
        &mut self,
        _project: &mut Project,
    ) -> Result<Option<EditLabel>, ProjectError> {
        // STUB(D): toggle between undo and redo.
        Ok(None)
    }
}
