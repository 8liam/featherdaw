//! Take group edits.

use crate::config::labels;
use crate::edit::types::Edit;
use crate::error::EditError;
use crate::ids::{ChannelId, TakeGroupId};
use crate::project::{PatternLane, Project, TakeGroup, TakeSource};

use super::util::{check_insert_index, compound};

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
    // Clips whose mute state switching back would not restore.
    let mut hand_muted = Vec::new();
    match &group.source {
        TakeSource::Notes { pattern, .. } => {
            let pattern_id = *pattern;
            let pattern_index = project
                .pattern_index(pattern_id)
                .ok_or(EditError::PatternNotFound(pattern_id))?;
            let Project {
                channels: rack,
                patterns,
                takes,
                ..
            } = project;
            // Lanes of deleted channels stay in their take, out of the
            // pattern, so undoing the delete and the switch gets them back.
            let exists = |lane: &PatternLane| rack.iter().any(|channel| channel.id == lane.channel);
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
            let previous_lanes = &mut passes[previous as usize].lanes;
            previous_lanes.retain(|lane| !exists(lane));
            previous_lanes.extend(recorded);
            previous_lanes.sort_by_key(|lane| lane.channel);
            *lanes = kept;
            lanes.extend(
                passes[take as usize]
                    .lanes
                    .iter()
                    .filter(|lane| exists(lane))
                    .cloned(),
            );
            lanes.sort_by_key(|lane| lane.channel);
        }
        TakeSource::Audio { clips } => {
            let clips = clips.clone();
            for clip in &mut project.playlist.clips {
                if let Some(pass) = clips.iter().position(|id| *id == clip.id) {
                    if clip.muted != (pass != previous as usize) {
                        hand_muted.push(*clip);
                    }
                    clip.muted = pass != take as usize;
                }
            }
        }
    }
    project.takes[index].active = take;
    let back = Edit::SelectTake {
        group: id,
        take: previous,
    };
    if hand_muted.is_empty() {
        return Ok(back);
    }
    Ok(compound(
        labels::SELECT_TAKE,
        vec![back, Edit::ReplaceClips { clips: hand_muted }],
    ))
}
