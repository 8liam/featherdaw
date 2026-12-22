//! Step sequencer and piano roll commands.

use std::sync::Arc;

use studio_core::time::{step_to_tick, ticks_per_step};
use studio_core::{
    ChannelId, ChannelKind, CurvePoint, DEFAULT_ROOT_KEY, Edit, Note, NoteCurves, NoteExpression,
    NoteId, PatternId, Project, Tick,
};

use super::types::Built;
use super::validate;
use crate::command::{NoteSelection, NoteSpec, WriteMode};
use crate::config::{DEFAULT_VELOCITY, MAX_NOTES_PER_COMMAND, MAX_STEPS, NOTES_FIELD};
use crate::error::{ControlError, Invalid};
use crate::view::Response;

/// The lane's notes, after checking that the pattern and channel exist.
pub(super) fn lane_notes(
    project: &Project,
    pattern: PatternId,
    channel: ChannelId,
) -> Result<Vec<Note>, ControlError> {
    validate::channel(project, channel)?;
    let pattern = validate::pattern(project, pattern)?;
    Ok(pattern
        .lane(channel)
        .map(|lane| lane.notes.clone())
        .unwrap_or_default())
}

fn root_key(project: &Project, channel: ChannelId) -> u8 {
    match project.channel(channel).map(|channel| &channel.kind) {
        Some(ChannelKind::Sampler { root_key, .. }) => *root_key,
        _ => DEFAULT_ROOT_KEY,
    }
}

fn add_and_remove(
    pattern: PatternId,
    channel: ChannelId,
    removed: Vec<NoteId>,
    added: Vec<Note>,
) -> Vec<Edit> {
    let mut edits = Vec::new();
    if !removed.is_empty() {
        edits.push(Edit::RemoveNotes {
            pattern,
            channel,
            ids: removed,
        });
    }
    if !added.is_empty() {
        edits.push(Edit::AddNotes {
            pattern,
            channel,
            notes: added,
        });
    }
    edits
}

pub(super) fn set_steps(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    steps: &[bool],
    velocity: Option<f32>,
) -> Result<Built, ControlError> {
    validate::count(steps.len(), MAX_STEPS)?;
    let velocity = validate::velocity(velocity.unwrap_or(DEFAULT_VELOCITY))?;
    let existing = lane_notes(project, pattern, channel)?;
    let key = root_key(project, channel);
    // In a step lane, a step pitched or shifted by the graph editor is still
    // that step; elsewhere only a plain step on the root key is.
    let steps_only = studio_core::rack::plain_lane(&existing);
    let mut removed = Vec::new();
    let mut added = Vec::new();
    for (index, on) in steps.iter().enumerate() {
        let start = step_to_tick(index as u64);
        let cell = u32::try_from(index).ok();
        let mut at_step = existing.iter().filter(|note| {
            if steps_only {
                studio_core::rack::step_cell(note) == cell
            } else {
                note.start == start && note.key == key
            }
        });
        if *on {
            if at_step.next().is_none() {
                added.push(Note {
                    id: project.allocate_note_id(),
                    start,
                    length: ticks_per_step(),
                    key,
                    velocity,
                    pan: 0.0,
                    muted: false,
                    expr: Default::default(),
                });
            }
        } else {
            removed.extend(at_step.map(|note| note.id));
        }
    }
    let response = Response::StepsSet {
        added: added.iter().map(|note| note.id).collect(),
        removed: removed.len(),
    };
    let edits = add_and_remove(pattern, channel, removed, added);
    Ok(Built::new(edits, response))
}

fn note_from(project: &mut Project, spec: &NoteSpec) -> Result<Note, Invalid> {
    validate::song_end(spec.start, spec.length)?;
    Ok(Note {
        id: project.allocate_note_id(),
        start: spec.start,
        length: validate::length(spec.length)?,
        key: validate::key(spec.key)?,
        velocity: validate::velocity(spec.velocity.unwrap_or(DEFAULT_VELOCITY))?,
        pan: validate::pan(spec.pan.unwrap_or(0.0))?,
        muted: false,
        expr: expression(spec)?,
    })
}

/// The spec's expression fields, with defaults for the ones it leaves out.
fn expression(spec: &NoteSpec) -> Result<NoteExpression, Invalid> {
    let base = NoteExpression::default();
    Ok(NoteExpression {
        release: validate::release(spec.release.unwrap_or(base.release))?,
        mod_x: validate::modulation(spec.mod_x.unwrap_or(base.mod_x))?,
        mod_y: validate::modulation(spec.mod_y.unwrap_or(base.mod_y))?,
        glide: spec.glide.map_or(base.glide, Into::into),
        color: spec.color.map_or(Ok(base.color), validate::note_color)?,
        fine_pitch: validate::fine_pitch(spec.fine_pitch.unwrap_or(base.fine_pitch))?,
        group: spec.group,
        accent: spec.accent,
        curves: curves(spec)?,
    })
}

fn curves(spec: &NoteSpec) -> Result<Option<Arc<NoteCurves>>, Invalid> {
    let points = |points: &[(u64, f32)]| {
        points
            .iter()
            .map(|&(at, value)| CurvePoint {
                at: Tick(at),
                value,
            })
            .collect()
    };
    let curves = NoteCurves {
        bend: points(&spec.bend),
        pressure: points(&spec.pressure),
        timbre: points(&spec.timbre),
    };
    if !curves.is_valid() {
        return Err(Invalid::NoteCurves);
    }
    Ok(curves.shared())
}

pub(super) fn write(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    specs: &[NoteSpec],
    mode: WriteMode,
) -> Result<Built, ControlError> {
    validate::count(specs.len(), MAX_NOTES_PER_COMMAND)?;
    let existing = lane_notes(project, pattern, channel)?;
    let notes = specs
        .iter()
        .enumerate()
        .map(|(index, spec)| note_from(project, spec).map_err(|error| error.at(NOTES_FIELD, index)))
        .collect::<Result<Vec<_>, _>>()?;
    let removed: Vec<NoteId> = match mode {
        WriteMode::Add => Vec::new(),
        WriteMode::ReplaceLane => existing.iter().map(|note| note.id).collect(),
    };
    let response = Response::NotesWritten {
        notes: notes.iter().map(|note| note.id).collect(),
        removed: removed.len(),
    };
    let edits = add_and_remove(pattern, channel, removed, notes);
    Ok(Built::new(edits, response))
}

/// `start..end`, or an error when it holds no tick.
pub(super) fn tick_range(start: Tick, end: Tick) -> Result<std::ops::Range<Tick>, Invalid> {
    if end <= start {
        Err(Invalid::EmptyRange {
            start: start.0,
            end: end.0,
        })
    } else {
        Ok(start..end)
    }
}

pub(super) fn clear(
    project: &Project,
    pattern: PatternId,
    channel: ChannelId,
    selection: NoteSelection,
) -> Result<Built, ControlError> {
    let existing = lane_notes(project, pattern, channel)?;
    let removed: Vec<NoteId> = match selection {
        NoteSelection::All => existing.iter().map(|note| note.id).collect(),
        NoteSelection::Range { start, end } => {
            let range = tick_range(start, end)?;
            existing
                .iter()
                .filter(|note| range.contains(&note.start))
                .map(|note| note.id)
                .collect()
        }
        NoteSelection::Ids { ids } => ids,
    };
    let response = Response::NotesCleared {
        removed: removed.len(),
    };
    let edits = add_and_remove(pattern, channel, removed, Vec::new());
    Ok(Built::new(edits, response))
}
