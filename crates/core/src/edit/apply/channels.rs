//! Channel edits.

use crate::config::{MAX_CHANNELS, labels};
use crate::edit::types::{ChannelField, Edit};
use crate::error::EditError;
use crate::ids::{ChannelId, MixerTrackIndex};
use crate::project::{Channel, ClipSource, LaunchContent, Project};

use super::performance::take_slots;
use super::util::{check_insert_index, compound};

fn position(project: &Project, id: ChannelId) -> Result<usize, EditError> {
    project
        .channel_index(id)
        .ok_or(EditError::ChannelNotFound(id))
}

fn check_route(project: &Project, track: MixerTrackIndex) -> Result<(), EditError> {
    project
        .mixer_track(track)
        .map(|_| ())
        .ok_or(EditError::MixerTrackOutOfRange(track))
}

pub(super) fn add(
    project: &mut Project,
    channel: Channel,
    index: usize,
) -> Result<Edit, EditError> {
    if project.channels.len() >= MAX_CHANNELS {
        return Err(EditError::LimitReached);
    }
    check_insert_index(index, project.channels.len())?;
    check_route(project, channel.mixer_track)?;
    let id = channel.id;
    if project.channel(id).is_some() {
        return Err(EditError::DuplicateId(u64::from(id.0)));
    }
    project.channels.insert(index, channel);
    Ok(Edit::RemoveChannel { id })
}

pub(super) fn remove(project: &mut Project, id: ChannelId) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let channel = project.channels.remove(index);
    let mut restore = vec![Edit::AddChannel { channel, index }];

    for pattern in &mut project.patterns {
        if let Some(at) = pattern.lanes.iter().position(|lane| lane.channel == id) {
            let lane = pattern.lanes.remove(at);
            restore.push(Edit::AddNotes {
                pattern: pattern.id,
                channel: id,
                notes: lane.notes,
            });
        }
    }

    let (removed, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut project.playlist.clips)
        .into_iter()
        .partition(
            |clip| matches!(clip.source, ClipSource::Audio { channel, .. } if channel == id),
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
                LaunchContent::Clip { source: ClipSource::Audio { channel, .. }, .. } if channel == id
            )
        },
        &mut restore,
    );

    Ok(compound(labels::REMOVE_CHANNEL, restore))
}

pub(super) fn reorder(project: &mut Project, id: ChannelId, to: usize) -> Result<Edit, EditError> {
    let from = position(project, id)?;
    if to >= project.channels.len() {
        return Err(EditError::IndexOutOfRange(to));
    }
    let channel = project.channels.remove(from);
    project.channels.insert(to, channel);
    Ok(Edit::MoveChannel { id, to: from })
}

pub(super) fn set(
    project: &mut Project,
    id: ChannelId,
    field: ChannelField,
) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    if let ChannelField::MixerTrack(track) = field {
        check_route(project, track)?;
    }
    let channel = &mut project.channels[index];
    let previous = match field {
        ChannelField::Name(value) => {
            ChannelField::Name(std::mem::replace(&mut channel.name, value))
        }
        ChannelField::Color(value) => {
            ChannelField::Color(std::mem::replace(&mut channel.color, value))
        }
        ChannelField::Volume(value) => {
            ChannelField::Volume(std::mem::replace(&mut channel.volume, value))
        }
        ChannelField::Pan(value) => ChannelField::Pan(std::mem::replace(&mut channel.pan, value)),
        ChannelField::Muted(value) => {
            ChannelField::Muted(std::mem::replace(&mut channel.muted, value))
        }
        ChannelField::MixerTrack(value) => {
            ChannelField::MixerTrack(std::mem::replace(&mut channel.mixer_track, value))
        }
        ChannelField::Kind(value) => {
            ChannelField::Kind(std::mem::replace(&mut channel.kind, value))
        }
        ChannelField::Voice(value) => {
            ChannelField::Voice(std::mem::replace(&mut channel.voice, value.clamped()))
        }
        ChannelField::MuteLocked(value) => {
            ChannelField::MuteLocked(std::mem::replace(&mut channel.mute_locked, value))
        }
        ChannelField::Icon(value) => {
            ChannelField::Icon(std::mem::replace(&mut channel.icon, value))
        }
        ChannelField::LoopSteps(value) => {
            ChannelField::LoopSteps(std::mem::replace(&mut channel.loop_steps, value))
        }
        ChannelField::Group(value) => {
            ChannelField::Group(std::mem::replace(&mut channel.group, value))
        }
    };
    Ok(Edit::SetChannel {
        id,
        field: previous,
    })
}
