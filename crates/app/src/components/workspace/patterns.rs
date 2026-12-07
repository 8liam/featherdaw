//! Pattern commands.

use std::borrow::Cow;

use gpui::{Context, Window};
use studio_core::{Edit, EditLabel, Pattern, PatternField, PatternId};
use studio_state::AppState;

use super::config::{CLONE_PATTERN_LABEL, CLONE_SUFFIX, RENAME_PATTERN_TITLE};
use super::types::Workspace;
use crate::components::dialogs;

/// Applies an edit and selects `pattern` when it succeeds.
fn apply_and_select(edit: Edit, pattern: PatternId, cx: &mut Context<Workspace>) {
    let app = AppState::global(cx);
    let (project, workspace) = (app.project.clone(), app.workspace.clone());
    let result = project.update(cx, |store, cx| store.apply(edit, cx));
    match result {
        Ok(()) => workspace.update(cx, |state, cx| state.set_current_pattern(pattern, cx)),
        Err(error) => tracing::warn!(%error, "pattern command failed"),
    }
}

impl Workspace {
    /// Selects the next pattern without notes, adding one if none is left.
    pub(super) fn next_empty_pattern(&mut self, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let (project, workspace) = (app.project.clone(), app.workspace.clone());
        let current = workspace.read(cx).current_pattern;
        let patterns = &project.read(cx).project().patterns;
        let after = patterns
            .iter()
            .position(|pattern| pattern.id == current)
            .map_or(0, |index| index + 1);
        let empty = patterns
            .iter()
            .cycle()
            .skip(after)
            .take(patterns.len())
            .find(|pattern| pattern.lanes.is_empty() && pattern.id != current)
            .map(|pattern| pattern.id);
        if let Some(empty) = empty {
            workspace.update(cx, |state, cx| state.set_current_pattern(empty, cx));
            return;
        }
        let index = patterns.len();
        let id = project.update(cx, |store, _| store.allocate_pattern_id());
        let pattern = Pattern::numbered(id, index + 1);
        apply_and_select(Edit::AddPattern { pattern, index }, id, cx);
    }

    /// Copies the current pattern, with new note ids, after itself.
    pub(super) fn clone_pattern(&mut self, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let project = app.project.clone();
        let current = app.workspace.read(cx).current_pattern;
        let source = project.read(cx).project();
        let (Some(index), Some(pattern)) = (source.pattern_index(current), source.pattern(current))
        else {
            return;
        };
        let mut copy = pattern.clone();
        copy.name.push_str(CLONE_SUFFIX);
        project.update(cx, |store, _| {
            copy.id = store.allocate_pattern_id();
            for note in copy.lanes.iter_mut().flat_map(|lane| &mut lane.notes) {
                note.id = store.allocate_note_id();
            }
        });
        let id = copy.id;
        let edit = Edit::Batch {
            label: EditLabel(Cow::Borrowed(CLONE_PATTERN_LABEL)),
            edits: vec![Edit::AddPattern {
                pattern: copy,
                index: index + 1,
            }],
        };
        apply_and_select(edit, id, cx);
    }

    pub(super) fn rename_pattern(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let current = app.workspace.read(cx).current_pattern;
        let Some(pattern) = app.project.read(cx).project().pattern(current) else {
            return;
        };
        let name = pattern.name.clone();
        let project = app.project.clone();
        dialogs::rename(
            RENAME_PATTERN_TITLE.into(),
            name.into(),
            move |name, cx| {
                let edit = Edit::SetPattern {
                    id: current,
                    field: PatternField::Name(name),
                };
                project.update(cx, |store, cx| {
                    if let Err(error) = store.apply(edit, cx) {
                        tracing::warn!(%error, "could not rename the pattern");
                    }
                });
            },
            window,
            cx,
        );
    }
}
