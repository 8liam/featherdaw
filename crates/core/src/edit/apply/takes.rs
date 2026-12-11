//! Take group edits.

use crate::edit::types::Edit;
use crate::error::EditError;
use crate::ids::{ChannelId, TakeGroupId};
use crate::project::{Project, TakeGroup, TakeSource};

use super::util::check_insert_index;

fn position(project: &Project, id: TakeGroupId) -> Result<usize, EditError> {
    project
        .takes
        .iter()
        .position(|group| group.id == id)
        .ok_or(EditError::TakeGroupNotFound(id))
}

pub(super) fn add(
    project: &mut Project,
    group: TakeGroup,
    index: usize,
) -> Result<Edit, EditError> {
    check_insert_index(index, project.takes.len())?;
    let id = group.id;
    if project.takes.iter().any(|existing| existing.id == id) {
        return Err(EditError::DuplicateId(u64::from(id.0)));
    }
    if group.active as usize >= group.len() {
        return Err(EditError::TakeNotFound(id, group.active));
    }
    project.takes.insert(index, group);
    Ok(Edit::RemoveTakeGroup { id })
}

pub(super) fn remove(project: &mut Project, id: TakeGroupId) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let group = project.takes.remove(index);
    Ok(Edit::AddTakeGroup { group, index })
}

pub(super) fn select(project: &mut Project, id: TakeGroupId, take: u32) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let group = &project.takes[index];
    if take as usize >= group.len() {
        return Err(EditError::TakeNotFound(id, take));
    }
    let previous = group.active;
    match &group.source {
        TakeSource::Notes { pattern, .. } => {
            let pattern_id = *pattern;
            let pattern_index = project
                .pattern_index(pattern_id)
                .ok_or(EditError::PatternNotFound(pattern_id))?;
            let Project {
                patterns, takes, ..
            } = project;
            let TakeSource::Notes { takes: passes, .. } = &mut takes[index].source else {
                unreachable!("matched as notes above");
            };
            let mut channels: Vec<ChannelId> = passes
                .iter()
                .flat_map(|pass| pass.lanes.iter().map(|lane| lane.channel))
                .collect();
            channels.sort_unstable();
            channels.dedup();
            let lanes = &mut patterns[pattern_index].lanes;
            let (recorded, kept): (Vec<_>, Vec<_>) = std::mem::take(lanes)
                .into_iter()
                .partition(|lane| channels.binary_search(&lane.channel).is_ok());
            passes[previous as usize].lanes = recorded;
            *lanes = kept;
            lanes.extend(passes[take as usize].lanes.iter().cloned());
            lanes.sort_by_key(|lane| lane.channel);
        }
        TakeSource::Audio { clips } => {
            let clips = clips.clone();
            for clip in &mut project.playlist.clips {
                if let Some(pass) = clips.iter().position(|id| *id == clip.id) {
                    clip.muted = pass != take as usize;
                }
            }
        }
    }
    project.takes[index].active = take;
    Ok(Edit::SelectTake {
        group: id,
        take: previous,
    })
}
