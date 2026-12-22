//! Note edits. Lanes are sorted by channel and dropped when empty, and notes are
//! sorted by start then id, so that undo restores a project exactly.

use std::collections::{HashMap, HashSet};

use crate::edit::types::Edit;
use crate::error::EditError;
use crate::ids::{ChannelId, NoteId, PatternId};
use crate::project::{Note, Pattern, PatternLane, Project};

use super::patterns::position;
use super::util::{first_duplicate, first_missing};

fn sort_notes(notes: &mut [Note]) {
    notes.sort_by_key(|note| (note.start, note.id));
}

/// Puts a pattern's lanes into the canonical order.
pub(super) fn normalize_lanes(pattern: &mut Pattern) {
    pattern.lanes.retain(|lane| !lane.notes.is_empty());
    pattern.lanes.sort_by_key(|lane| lane.channel);
    for lane in &mut pattern.lanes {
        sort_notes(&mut lane.notes);
    }
}

fn target(project: &Project, pattern: PatternId, channel: ChannelId) -> Result<usize, EditError> {
    let index = position(project, pattern)?;
    if project.channel(channel).is_none() {
        return Err(EditError::ChannelNotFound(channel));
    }
    Ok(index)
}

fn lane_note_ids(pattern: &Pattern, channel: ChannelId) -> impl Iterator<Item = NoteId> {
    pattern
        .lane(channel)
        .into_iter()
        .flat_map(|lane| lane.notes.iter().map(|note| note.id))
}

pub(super) fn add(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    notes: Vec<Note>,
) -> Result<Edit, EditError> {
    let index = target(project, pattern, channel)?;
    let entry = &mut project.patterns[index];
    let ids: Vec<NoteId> = notes.iter().map(|note| note.id).collect();
    if let Some(id) = first_duplicate(lane_note_ids(entry, channel), ids.iter().copied()) {
        return Err(EditError::DuplicateId(id.0));
    }
    match entry.lanes.iter_mut().find(|lane| lane.channel == channel) {
        Some(lane) => lane.notes.extend(notes),
        None => entry.lanes.push(PatternLane { channel, notes }),
    }
    normalize_lanes(entry);
    Ok(Edit::RemoveNotes {
        pattern,
        channel,
        ids,
    })
}

pub(super) fn remove(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    ids: Vec<NoteId>,
) -> Result<Edit, EditError> {
    let index = target(project, pattern, channel)?;
    let entry = &mut project.patterns[index];
    if let Some(id) = first_missing(lane_note_ids(entry, channel), ids.iter().copied()) {
        return Err(EditError::NoteNotFound(id));
    }
    let doomed: HashSet<NoteId> = ids.into_iter().collect();
    let mut removed = Vec::with_capacity(doomed.len());
    if let Some(lane) = entry.lanes.iter_mut().find(|lane| lane.channel == channel) {
        lane.notes.retain(|note| {
            let keep = !doomed.contains(&note.id);
            if !keep {
                removed.push(note.clone());
            }
            keep
        });
    }
    normalize_lanes(entry);
    Ok(Edit::AddNotes {
        pattern,
        channel,
        notes: removed,
    })
}

pub(super) fn replace(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    notes: Vec<Note>,
) -> Result<Edit, EditError> {
    let index = target(project, pattern, channel)?;
    let entry = &mut project.patterns[index];
    let wanted = || notes.iter().map(|note| note.id);
    if let Some(id) = first_duplicate([], wanted()) {
        return Err(EditError::DuplicateId(id.0));
    }
    if let Some(id) = first_missing(lane_note_ids(entry, channel), wanted()) {
        return Err(EditError::NoteNotFound(id));
    }
    let mut incoming: HashMap<NoteId, Note> =
        notes.into_iter().map(|note| (note.id, note)).collect();
    let mut previous = Vec::with_capacity(incoming.len());
    if let Some(lane) = entry.lanes.iter_mut().find(|lane| lane.channel == channel) {
        for note in &mut lane.notes {
            if let Some(new) = incoming.remove(&note.id) {
                previous.push(std::mem::replace(note, new));
            }
        }
    }
    normalize_lanes(entry);
    Ok(Edit::ReplaceNotes {
        pattern,
        channel,
        notes: previous,
    })
}
