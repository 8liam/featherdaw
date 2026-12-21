//! Controller links and the score logger, fed by MIDI input.

use std::time::{Duration, Instant};

use gpui::{App, Context};
use studio_core::{
    ChannelId, ChannelKind, ControlInput, ControllerLink, Edit, EditLabel, LearnError, LinkMotion,
    LinkTarget, Note, NoteExpression, PatternId, TransportControl, active_links, with_link,
};
use studio_project::{ProcessorHost, link_current, link_edit};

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
        target: LinkTarget,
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

/// Opens "Link to controller" for `target`: the dialog's draft starts with
/// default settings and auto detect, so the next moved control fills it.
pub fn start_controller_learn(target: impl Into<LinkTarget>, cx: &mut App) {
    let target = target.into();
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| {
        state.controller_learn.arm(target);
        state.set_hint(LEARN_HINT, cx);
    });
}

/// Opens "Link to controller" for the control the user moved last. Returns
/// false when nothing was moved yet.
pub fn start_last_tweaked_learn(cx: &mut App) -> bool {
    let Some(target) = AppState::global(cx).engine.read(cx).last_tweaked() else {
        set_hint(NOTHING_TWEAKED_HINT.to_owned(), cx);
        return false;
    };
    start_controller_learn(target, cx);
    true
}

/// Changes the draft of the open "Link to controller" dialog.
pub fn update_controller_learn(change: impl FnOnce(&mut studio_core::LearnState), cx: &mut App) {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| {
        change(&mut state.controller_learn);
        cx.notify();
    });
}

/// Saves the link of the open "Link to controller" dialog, in the project
/// or, with `global`, in the settings. Replaces a link on the same control.
pub fn accept_controller_learn(global: bool, cx: &mut App) -> Result<ControllerLink, String> {
    let app = AppState::global(cx);
    let (project, workspace) = (app.project.clone(), app.workspace.clone());
    let link = workspace
        .update(cx, |state, cx| {
            let result = state.controller_learn.accept();
            cx.notify();
            result
        })
        .map_err(|error: LearnError| error.to_string())?;
    if global {
        let links = with_link(&workspace.read(cx).global_links, link);
        set_global_links(links, cx).map_err(|error| error.to_string())?;
    } else {
        let links = with_link(&project.read(cx).project().controller_links, link);
        project
            .update(cx, |store, cx| {
                store.apply(Edit::SetControllerLinks { links }, cx)
            })
            .map_err(|error| error.to_string())?;
    }
    set_hint(format!("{LINKED_HINT} {}", link.cc), cx);
    Ok(link)
}

/// Replaces the global links and saves them in the settings.
pub fn set_global_links(links: Vec<ControllerLink>, cx: &mut App) -> Result<(), StateError> {
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, |state, cx| {
        state.global_links.clone_from(&links);
        cx.notify();
    });
    let mut settings = studio_project::load_settings()?;
    settings.controller_links = links;
    studio_project::save_settings(&settings)?;
    Ok(())
}

/// Removes the project link (or, with `global`, the global link) on the
/// same control as `link`.
pub fn remove_controller_link(
    link: ControllerLink,
    global: bool,
    cx: &mut App,
) -> Result<(), StateError> {
    let app = AppState::global(cx);
    let (project, workspace) = (app.project.clone(), app.workspace.clone());
    let keep = |links: &[ControllerLink]| -> Vec<ControllerLink> {
        links
            .iter()
            .filter(|other| !other.same_control(&link))
            .copied()
            .collect()
    };
    if global {
        let links = keep(&workspace.read(cx).global_links);
        return set_global_links(links, cx);
    }
    let links = keep(&project.read(cx).project().controller_links);
    project.update(cx, |store, cx| {
        store.apply(Edit::SetControllerLinks { links }, cx)
    })
}

fn param_descriptor(
    host: &ProcessorHost,
    target: LinkTarget,
) -> Option<studio_plugin::ParamDescriptor> {
    let Some(studio_core::AutomationTarget::Processor { owner, param }) = target.value() else {
        return None;
    };
    host.controller(owner)?
        .params()
        .iter()
        .find(|descriptor| descriptor.id == param)
        .cloned()
}

/// What a MIDI message did to the controller links.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ControlOutcome {
    /// A link or the open "Link to controller" dialog took the message, so
    /// it should not also play a note or bend the live channel.
    pub consumed: bool,
    /// Transport buttons the message pressed, in link order.
    pub transport: Vec<TransportControl>,
}

/// Handles a MIDI control change: fills the open "Link to controller"
/// dialog, else moves every value linked to it.
pub fn control_change(
    channel: u8,
    cc: u8,
    value: u8,
    now: Instant,
    cx: &mut App,
) -> ControlOutcome {
    let input = ControlInput {
        channel,
        source: studio_core::LinkSource::Cc,
        number: cc,
        value: u16::from(value),
    };
    control_input(input, now, cx)
}

/// Handles a MIDI message: fills the open "Link to controller" dialog
/// when it auto detects, else moves every value linked to the message.
/// Project links override global links on the same control. Moves are
/// recorded as automation while automation recording runs.
pub fn control_input(input: ControlInput, now: Instant, cx: &mut App) -> ControlOutcome {
    let app = AppState::global(cx);
    let (project, workspace) = (app.project.clone(), app.workspace.clone());
    let detected = workspace.update(cx, |state, cx| {
        let detected = state.controller_learn.feed(&input);
        if detected {
            cx.notify();
        }
        detected
    });
    if detected {
        return ControlOutcome {
            consumed: true,
            transport: Vec::new(),
        };
    }
    let links: Vec<ControllerLink> = {
        let global = &workspace.read(cx).global_links;
        active_links(&project.read(cx).project().controller_links, global, &input)
            .copied()
            .collect()
    };
    let mut outcome = ControlOutcome {
        consumed: !links.is_empty(),
        transport: Vec::new(),
    };
    for link in links {
        let mut motion = workspace
            .read(cx)
            .link_motions
            .iter()
            .find(|(other, _)| other.same_control(&link) && other.target == link.target)
            .map_or_else(LinkMotion::default, |(_, motion)| *motion);
        if let Some(control) = link.target.transport() {
            if motion.pressed(&input) {
                outcome.transport.push(control);
            }
        } else {
            move_link(&link, &input, &mut motion, now, cx);
        }
        workspace.update(cx, |state, _| {
            let motions = &mut state.link_motions;
            motions
                .retain(|(other, _)| !(other.same_control(&link) && other.target == link.target));
            motions.push((link, motion));
        });
    }
    outcome
}

fn move_link(
    link: &ControllerLink,
    input: &ControlInput,
    motion: &mut LinkMotion,
    now: Instant,
    cx: &mut App,
) {
    let app = AppState::global(cx);
    let (project, engine) = (app.project.clone(), app.engine.clone());
    let target = link.target;
    let descriptor = param_descriptor(engine.read(cx).processors(), target);
    let model = project.read(cx).project();
    let Some(current) = link_current(model, target, descriptor.as_ref()) else {
        return;
    };
    let Some(position) = motion.next_position(link, input, current) else {
        return;
    };
    let Some((edit, plain)) = link_edit(model, target, position, descriptor.as_ref()) else {
        return;
    };
    let result = project.update(cx, |store, cx| {
        store.apply_controller(edit, target, now, cx)
    });
    if let Err(error) = result {
        tracing::warn!(%error, "controller change refused");
        return;
    }
    if let Some(value) = target.value() {
        engine.update(cx, |engine, _| engine.capture_automation(value, plain));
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

#[cfg(test)]
mod tests;
