//! Pattern commands.

use std::borrow::Cow;

use gpui::{Context, Window};
use studio_core::{Edit, EditLabel, Pattern, PatternField, PatternId};
use studio_state::AppState;

use super::config::{
    CLONE_PATTERN_LABEL, CLONE_SUFFIX, LAST_PATTERN_KEPT, PATTERN_COLOR_CYCLE, RENAME_PATTERN_TITLE,
};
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

/// Where the search for an empty pattern starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EmptySearch {
    /// After the current pattern, wrapping round (F4).
    AfterCurrent,
    /// At the top of the list (Shift+F4).
    FromStart,
}

/// A step up or down the pattern list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum PatternStep {
    /// Towards the top.
    Up,
    /// Towards the bottom.
    Down,
}

impl Workspace {
    /// Selects an empty pattern other than the current one, adding one at
    /// the end if none is left.
    pub(super) fn empty_pattern(&mut self, search: EmptySearch, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let (project, workspace) = (app.project.clone(), app.workspace.clone());
        let current = workspace.read(cx).current_pattern;
        let patterns = &project.read(cx).project().patterns;
        let start = match search {
            EmptySearch::FromStart => 0,
            EmptySearch::AfterCurrent => patterns
                .iter()
                .position(|pattern| pattern.id == current)
                .map_or(0, |index| index + 1),
        };
        let empty = patterns
            .iter()
            .cycle()
            .skip(start)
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

    /// FL's F4: the next empty pattern, then the rename dialog for it.
    pub(super) fn next_empty_pattern_named(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.empty_pattern(EmptySearch::AfterCurrent, cx);
        self.rename_pattern(window, cx);
    }

    /// Inserts an empty pattern before the current one and selects it.
    pub(super) fn insert_pattern(&mut self, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let project = app.project.clone();
        let current = app.workspace.read(cx).current_pattern;
        let source = project.read(cx).project();
        let count = source.patterns.len();
        let index = source.pattern_index(current).unwrap_or(count);
        let id = project.update(cx, |store, _| store.allocate_pattern_id());
        // Numbered after the last pattern, so it does not repeat the names after it.
        let pattern = Pattern::numbered(id, count + 1);
        apply_and_select(Edit::AddPattern { pattern, index }, id, cx);
    }

    /// Deletes the current pattern with its clips and selects the pattern
    /// that takes its place. The last pattern stays: the rack and piano roll
    /// always edit one.
    pub(super) fn delete_pattern(&mut self, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let (project, workspace) = (app.project.clone(), app.workspace.clone());
        let current = workspace.read(cx).current_pattern;
        let source = project.read(cx).project();
        let Some(index) = source.pattern_index(current) else {
            return;
        };
        if source.patterns.len() <= 1 {
            workspace.update(cx, |state, cx| state.set_hint(LAST_PATTERN_KEPT, cx));
            return;
        }
        let result = project.update(cx, |store, cx| {
            store.apply(Edit::RemovePattern { id: current }, cx)
        });
        if let Err(error) = result {
            tracing::warn!(%error, "could not delete the pattern");
            return;
        }
        let patterns = &project.read(cx).project().patterns;
        let next = patterns[index.min(patterns.len() - 1)].id;
        workspace.update(cx, |state, cx| state.set_current_pattern(next, cx));
    }

    /// Moves the current pattern one place. Nothing happens at either end.
    pub(super) fn move_pattern(&mut self, step: PatternStep, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let project = app.project.clone();
        let current = app.workspace.read(cx).current_pattern;
        let source = project.read(cx).project();
        let Some(index) = source.pattern_index(current) else {
            return;
        };
        let to = match step {
            PatternStep::Up => index.checked_sub(1),
            PatternStep::Down => Some(index + 1).filter(|&to| to < source.patterns.len()),
        };
        let Some(to) = to else {
            return;
        };
        project.update(cx, |store, cx| {
            if let Err(error) = store.apply(Edit::MovePattern { id: current, to }, cx) {
                tracing::warn!(%error, "could not move the pattern");
            }
        });
    }

    /// Copies the current pattern, with new note ids and its envelopes,
    /// after itself.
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
        let mut envelopes: Vec<_> = source
            .automation
            .iter()
            .filter(|envelope| envelope.pattern == Some(current))
            .cloned()
            .collect();
        let first = source.automation.len();
        project.update(cx, |store, _| {
            copy.id = store.allocate_pattern_id();
            for note in copy.lanes.iter_mut().flat_map(|lane| &mut lane.notes) {
                note.id = store.allocate_note_id();
            }
            for envelope in &mut envelopes {
                envelope.id = store.allocate_automation_id();
                envelope.pattern = Some(copy.id);
            }
        });
        let id = copy.id;
        let mut edits = vec![Edit::AddPattern {
            pattern: copy,
            index: index + 1,
        }];
        edits.extend(
            envelopes
                .into_iter()
                .enumerate()
                .map(|(offset, automation)| Edit::AddAutomation {
                    automation,
                    index: first + offset,
                }),
        );
        let edit = Edit::Batch {
            label: EditLabel(Cow::Borrowed(CLONE_PATTERN_LABEL)),
            edits,
        };
        apply_and_select(edit, id, cx);
    }

    /// Opens the rename dialog for the current pattern.
    pub(super) fn rename_pattern(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let app = AppState::global(cx);
        let current = app.workspace.read(cx).current_pattern;
        let Some(pattern) = app.project.read(cx).project().pattern(current) else {
            return;
        };
        let name = pattern.name.clone();
        let project = app.project.clone();
        let recolor_project = project.clone();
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
            move |cx| {
                recolor_project.update(cx, |store, cx| {
                    let Some(color) = store.project().pattern(current).map(|p| p.color) else {
                        return;
                    };
                    let edit = Edit::SetPattern {
                        id: current,
                        field: PatternField::Color(next_pattern_color(color)),
                    };
                    if let Err(error) = store.apply(edit, cx) {
                        tracing::warn!(%error, "could not recolor the pattern");
                    }
                });
            },
            window,
            cx,
        );
    }
}

/// The color after `color` in the F2 cycle; a color outside it starts the
/// cycle over.
fn next_pattern_color(color: studio_core::Rgb) -> studio_core::Rgb {
    let next = PATTERN_COLOR_CYCLE
        .iter()
        .position(|candidate| *candidate == color)
        .map_or(0, |index| (index + 1) % PATTERN_COLOR_CYCLE.len());
    PATTERN_COLOR_CYCLE[next]
}
