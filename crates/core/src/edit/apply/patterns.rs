//! Pattern edits.

use crate::config::labels;
use crate::edit::types::{Edit, PatternField};
use crate::error::EditError;
use crate::ids::PatternId;
use crate::project::{ClipSource, LaunchContent, Pattern, Project};

use super::automation;
use super::notes::normalize_lanes;
use super::performance::take_slots;
use super::util::{check_insert_index, compound};

pub(super) fn position(project: &Project, id: PatternId) -> Result<usize, EditError> {
    project
        .pattern_index(id)
        .ok_or(EditError::PatternNotFound(id))
}

pub(super) fn add(
    project: &mut Project,
    mut pattern: Pattern,
    index: usize,
) -> Result<Edit, EditError> {
    check_insert_index(index, project.patterns.len())?;
    let id = pattern.id;
    if project.pattern(id).is_some() {
        return Err(EditError::DuplicateId(u64::from(id.0)));
    }
    if let Some(lane) = pattern
        .lanes
        .iter()
        .find(|lane| project.channel(lane.channel).is_none())
    {
        return Err(EditError::ChannelNotFound(lane.channel));
    }
    normalize_lanes(&mut pattern);
    project.patterns.insert(index, pattern);
    Ok(Edit::RemovePattern { id })
}

pub(super) fn remove(project: &mut Project, id: PatternId) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let pattern = project.patterns.remove(index);
    let mut restore = vec![Edit::AddPattern { pattern, index }];

    let (removed, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut project.playlist.clips)
        .into_iter()
        .partition(
            |clip| matches!(clip.source, ClipSource::Pattern { pattern, .. } if pattern == id),
        );
    project.playlist.clips = kept;
    if !removed.is_empty() {
        restore.push(Edit::AddClips { clips: removed });
    }

    take_slots(
        project,
        |slot| {
            matches!(
                slot.content,
                LaunchContent::Clip { source: ClipSource::Pattern { pattern, .. }, .. } if pattern == id
            )
        },
        &mut restore,
    );

    // Its envelopes go with it, last first, so undo puts each back in place.
    let owned: Vec<_> = project
        .automation
        .iter()
        .filter(|envelope| envelope.pattern == Some(id))
        .map(|envelope| envelope.id)
        .collect();
    let mut envelopes = owned
        .into_iter()
        .rev()
        .map(|envelope| automation::remove(project, envelope))
        .collect::<Result<Vec<_>, _>>()?;
    envelopes.reverse();
    restore.extend(envelopes);

    Ok(compound(labels::REMOVE_PATTERN, restore))
}

pub(super) fn reorder(project: &mut Project, id: PatternId, to: usize) -> Result<Edit, EditError> {
    let from = position(project, id)?;
    if to >= project.patterns.len() {
        return Err(EditError::IndexOutOfRange(to));
    }
    let pattern = project.patterns.remove(from);
    project.patterns.insert(to, pattern);
    Ok(Edit::MovePattern { id, to: from })
}

pub(super) fn set(
    project: &mut Project,
    id: PatternId,
    field: PatternField,
) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let pattern = &mut project.patterns[index];
    let previous = match field {
        PatternField::Name(value) => {
            PatternField::Name(std::mem::replace(&mut pattern.name, value))
        }
        PatternField::Color(value) => {
            PatternField::Color(std::mem::replace(&mut pattern.color, value))
        }
        PatternField::Length(value) => {
            PatternField::Length(std::mem::replace(&mut pattern.length, value))
        }
    };
    Ok(Edit::SetPattern {
        id,
        field: previous,
    })
}
