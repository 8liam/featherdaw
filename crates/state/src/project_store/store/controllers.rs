//! Controller links and the score logger, fed by MIDI input.

use std::time::{Duration, Instant};

use gpui::{App, Context};
use studio_core::{
    AutomationTarget, ChannelId, ChannelKind, ControllerLink, Edit, EditLabel, Note,
    NoteExpression, PatternId,
};
use studio_project::{ProcessorHost, controller_edit};

use super::ProjectStore;
use super::files::set_hint;
use crate::app_state::AppState;
use crate::error::StateError;
use crate::project_store::config::*;

impl ProjectStore {
    /// Applies an edit made by a linked controller. Changes to one target
    /// in a burst share the undo step of the first.
    pub fn apply_controller(
        &mut self,
        edit: Edit,
        target: AutomationTarget,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> Result<(), StateError> {
        let continues = self.controller_burst.is_some_and(|(last, at, depth)| {
            last == target
                && now.saturating_duration_since(at) < CONTROLLER_BURST
                && self.history.undo_len() == depth
        });
        if continues {
            let scope = super::change_scope(&edit);
            studio_core::apply(&mut self.project, edit)?;
            self.changed(scope, cx);
        } else {
            let edit = Edit::Batch {
                label: EditLabel(CONTROLLER_MOVE_LABEL.into()),
                edits: vec![edit],
            };
            self.apply(edit, cx)?;
        }
        self.controller_burst = Some((target, now, self.history.undo_len()));
        Ok(())
    }
}

/// Arms "Link to controller": the next MIDI control change links to `target`.
pub fn start_controller_learn(target: AutomationTarget, cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| {
        state.controller_learn = Some(target);
        state.set_hint(LEARN_HINT, cx);
    });
}

fn param_descriptor(
    host: &ProcessorHost,
    target: AutomationTarget,
) -> Option<studio_plugin::ParamDescriptor> {
    let AutomationTarget::Processor { owner, param } = target else {
        return None;
    };
    host.controller(owner)?
        .params()
        .iter()
        .find(|descriptor| descriptor.id == param)
        .cloned()
}

/// Handles a MIDI control change: links it when "Link to controller" is
/// armed, else moves every value linked to it.
pub fn control_change(channel: u8, cc: u8, value: u8, now: Instant, cx: &mut App) {
    let app = AppState::global(cx);
    let (project, engine, workspace) = (
        app.project.clone(),
        app.engine.clone(),
        app.workspace.clone(),
    );
    if let Some(target) = workspace.update(cx, |state, _| state.controller_learn.take()) {
        let link = ControllerLink {
            midi_channel: None,
            cc,
            target,
        };
        let mut links: Vec<_> = project
            .read(cx)
            .project()
            .controller_links
            .iter()
            .filter(|other| !other.same_control(&link))
            .copied()
            .collect();
        links.push(link);
        let result = project.update(cx, |store, cx| {
            store.apply(Edit::SetControllerLinks { links }, cx)
        });
        match result {
            Ok(()) => set_hint(format!("{LINKED_HINT} {cc}"), cx),
            Err(error) => tracing::warn!(%error, "could not link controller"),
        }
        return;
    }
    let targets: Vec<AutomationTarget> =
        studio_project::links_for(project.read(cx).project(), channel, cc)
            .map(|link| link.target)
            .collect();
    for target in targets {
        let descriptor = param_descriptor(engine.read(cx).processors(), target);
        let Some(edit) = controller_edit(
            project.read(cx).project(),
            target,
            value,
            descriptor.as_ref(),
        ) else {
            continue;
        };
        let result = project.update(cx, |store, cx| {
            store.apply_controller(edit, target, now, cx)
        });
        if let Err(error) = result {
            tracing::warn!(%error, "controller change refused");
        }
    }
}

/// Why the score log could not be dumped.
#[derive(Debug, thiserror::Error)]
pub enum ScoreDumpError {
    /// No selected channel can take notes.
    #[error("select a channel that is not an audio clip first")]
    NoChannel,
    /// The project refused the notes.
    #[error(transparent)]
    State(#[from] StateError),
}

/// Writes the notes played on MIDI inputs in the last `minutes` (the whole
/// log when `None`) into the current pattern for the first selected channel,
/// at the song tempo, as one undo step. Returns the pattern, channel and
/// number of notes written.
pub fn dump_score_log(
    minutes: Option<u32>,
    now: Instant,
    cx: &mut App,
) -> Result<(PatternId, ChannelId, usize), ScoreDumpError> {
    let app = AppState::global(cx);
    let (project, workspace) = (app.project.clone(), app.workspace.clone());
    let state = workspace.read(cx);
    let model = project.read(cx).project();
    let pattern = state.current_pattern;
    let channel = state
        .selected_channels
        .iter()
        .copied()
        .find(|id| {
            model
                .channel(*id)
                .is_some_and(|channel| !matches!(channel.kind, ChannelKind::AudioClip { .. }))
        })
        .filter(|_| model.pattern(pattern).is_some())
        .ok_or(ScoreDumpError::NoChannel)?;
    let window =
        minutes.map(|minutes| Duration::from_secs(u64::from(minutes) * SECONDS_PER_MINUTE));
    let played = state.score_log.notes(now, window, model.tempo);
    if played.is_empty() {
        return Ok((pattern, channel, 0));
    }
    let count = played.len();
    let result = project.update(cx, |store, cx| {
        let notes = played
            .iter()
            .map(|note| Note {
                id: store.allocate_note_id(),
                start: note.start,
                length: note.length,
                key: note.key,
                velocity: note.velocity,
                pan: 0.0,
                muted: false,
                expr: NoteExpression::default(),
            })
            .collect();
        store.apply(
            Edit::Batch {
                label: EditLabel(SCORE_DUMP_LABEL.into()),
                edits: vec![Edit::AddNotes {
                    pattern,
                    channel,
                    notes,
                }],
            },
            cx,
        )
    });
    result?;
    Ok((pattern, channel, count))
}
