//! Recording, undoing and redoing edits.

use std::collections::VecDeque;

use studio_core::{Edit, EditLabel, Project};

use crate::config::HISTORY_LIMIT;
use crate::error::ProjectError;
use crate::types::History;

impl History {
    /// Remembers how to undo an edit that was just applied.
    pub fn record(&mut self, label: EditLabel, inverse: Edit) {
        if self.undo.len() == HISTORY_LIMIT {
            self.undo.pop_front();
        }
        self.undo.push_back((label, inverse));
        self.redo.clear();
        self.last_was_undo = false;
    }

    /// Number of edits available to undo.
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// Whether the next toggle will redo an edit.
    pub fn toggle_will_redo(&self) -> bool {
        self.last_was_undo
    }

    /// Undoes one step and returns its label.
    pub fn undo(&mut self, project: &mut Project) -> Result<Option<EditLabel>, ProjectError> {
        let label = transfer(project, &mut self.undo, &mut self.redo)?;
        if label.is_some() {
            self.last_was_undo = true;
        }
        Ok(label)
    }

    /// Redoes one step and returns its label.
    pub fn redo(&mut self, project: &mut Project) -> Result<Option<EditLabel>, ProjectError> {
        let label = transfer(project, &mut self.redo, &mut self.undo)?;
        if label.is_some() {
            self.last_was_undo = false;
        }
        Ok(label)
    }

    /// FL's Cmd+Z: redoes if the last action was an undo, otherwise undoes.
    pub fn undo_toggle(
        &mut self,
        project: &mut Project,
    ) -> Result<Option<EditLabel>, ProjectError> {
        if self.toggle_will_redo() {
            self.redo(project)
        } else {
            self.undo(project)
        }
    }
}

fn transfer(
    project: &mut Project,
    from: &mut VecDeque<(EditLabel, Edit)>,
    to: &mut VecDeque<(EditLabel, Edit)>,
) -> Result<Option<EditLabel>, ProjectError> {
    let Some((label, edit)) = from.back() else {
        return Ok(None);
    };
    let inverse = studio_core::apply(project, edit.clone())?;
    let label = label.clone();
    from.pop_back();
    to.push_back((label.clone(), inverse));
    Ok(Some(label))
}

#[cfg(test)]
mod tests;
