//! Turns parameter changes from plugin editors into undoable edits.

use std::time::Instant;

use gpui::{App, Context};
use studio_core::{Edit, ProcessorKey};
use studio_plugin::{ParamChange, ParamChangeKind, ParamId};
use studio_state::AppState;

use super::config::{COALESCE, CRASH_HINT};
use super::types::{PendingChange, PluginLibrary};
use crate::components::workspace::select_channel_of;

impl PluginLibrary {
    /// One idle pass: lets plugins run their main-thread work, then records
    /// finished gestures and settled changes. Returns whether an editor is
    /// open.
    pub(super) fn pump(&mut self, cx: &mut Context<Self>) -> bool {
        let engine = AppState::global(cx).engine.clone();
        let mut changes = std::mem::take(&mut self.changes);
        let was_open = self.editors_open;
        let (open, focused, crashed) = engine.update(cx, |bridge, cx| {
            let host = bridge.processors_mut();
            host.idle(&mut changes);
            let open = host.any_editor_open();
            // Editor buttons follow a window closed from its title bar.
            if open != was_open {
                cx.notify();
            }
            let focused = host.focused_editor();
            (open, focused, bridge.check_crashes(cx))
        });
        self.editors_open = open;
        if focused != self.focused {
            self.focused = focused;
            if let Some(key) = focused {
                select_channel_of(key, cx);
            }
        }
        if crashed {
            let workspace = AppState::global(cx).workspace.clone();
            workspace.update(cx, |state, cx| state.set_hint(CRASH_HINT.to_owned(), cx));
        }
        let now = Instant::now();
        let mut done: Vec<(ProcessorKey, ParamId, f64)> = Vec::new();
        for (key, change) in changes.drain(..) {
            self.note(key, change, now, &mut done);
        }
        self.changes = changes;
        self.pending.retain(|&(key, id), pending| {
            let settled = !pending.in_gesture && now.duration_since(pending.changed) >= COALESCE;
            if settled && let Some(value) = pending.value {
                done.push((key, id, value));
            }
            !settled
        });
        for (key, id, value) in done {
            record(key, id, value, cx);
        }
        open
    }

    fn note(
        &mut self,
        key: ProcessorKey,
        change: ParamChange,
        now: Instant,
        done: &mut Vec<(ProcessorKey, ParamId, f64)>,
    ) {
        let entry = self
            .pending
            .entry((key, change.id))
            .or_insert(PendingChange {
                value: None,
                in_gesture: false,
                changed: now,
            });
        match change.kind {
            ParamChangeKind::Begin => entry.in_gesture = true,
            ParamChangeKind::Value => {
                if change.value.is_finite() {
                    entry.value = Some(change.value);
                    entry.changed = now;
                }
            }
            ParamChangeKind::End => {
                if let Some(value) = entry.value {
                    done.push((key, change.id, value));
                }
                self.pending.remove(&(key, change.id));
            }
        }
    }
}

/// Stores a plugin's own change in the project as one undo step.
fn record(key: ProcessorKey, id: ParamId, value: f64, cx: &mut App) {
    let project = AppState::global(cx).project.clone();
    let unchanged = project
        .read(cx)
        .project()
        .processor(key)
        .is_none_or(|config| config.state.param(id) == Some(value));
    if unchanged {
        return;
    }
    let edit = Edit::SetProcessorParam {
        target: key,
        param: id,
        value: Some(value),
    };
    if let Err(error) = project.update(cx, |store, cx| store.apply(edit, cx)) {
        tracing::warn!(%error, "plugin change not recorded");
    }
}
