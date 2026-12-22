//! Playlist track and clip edits. Clips stay sorted by start then id.

use std::collections::{HashMap, HashSet};

use crate::config::labels;
use crate::edit::types::{Edit, MarkerField, PlaylistTrackField};
use crate::error::EditError;
use crate::ids::{ClipId, MarkerId, PlaylistTrackId};
use crate::project::{Clip, ClipSource, LoopRegion, PlaylistTrack, Project, TimeMarker};

use super::performance::take_slots;
use super::util::{check_insert_index, compound, first_duplicate, first_missing};

fn position(project: &Project, id: PlaylistTrackId) -> Result<usize, EditError> {
    project.track_index(id).ok_or(EditError::TrackNotFound(id))
}

fn sort_clips(clips: &mut [Clip]) {
    clips.sort_by_key(|clip| (clip.start, clip.id));
}

fn check_references(project: &Project, clips: &[Clip]) -> Result<(), EditError> {
    for clip in clips {
        position(project, clip.track)?;
        match clip.source {
            ClipSource::Pattern { pattern, .. } if project.pattern(pattern).is_none() => {
                return Err(EditError::PatternNotFound(pattern));
            }
            ClipSource::Audio { channel, .. } if project.channel(channel).is_none() => {
                return Err(EditError::ChannelNotFound(channel));
            }
            ClipSource::Automation { automation, .. }
                if project.automation(automation).is_none() =>
            {
                return Err(EditError::AutomationNotFound(automation));
            }
            ClipSource::Pattern { .. }
            | ClipSource::Audio { .. }
            | ClipSource::Automation { .. } => {}
        }
    }
    Ok(())
}

pub(super) fn add_track(
    project: &mut Project,
    track: PlaylistTrack,
    index: usize,
) -> Result<Edit, EditError> {
    check_insert_index(index, project.playlist.tracks.len())?;
    let id = track.id;
    if project.track(id).is_some() {
        return Err(EditError::DuplicateId(u64::from(id.0)));
    }
    project.playlist.tracks.insert(index, track);
    Ok(Edit::RemovePlaylistTrack { id })
}

pub(super) fn remove_track(project: &mut Project, id: PlaylistTrackId) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let track = project.playlist.tracks.remove(index);
    let mut restore = vec![Edit::AddPlaylistTrack { track, index }];
    let (removed, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut project.playlist.clips)
        .into_iter()
        .partition(|clip| clip.track == id);
    project.playlist.clips = kept;
    if !removed.is_empty() {
        restore.push(Edit::AddClips { clips: removed });
    }
    take_slots(project, |slot| slot.track == id, &mut restore);
    Ok(compound(labels::REMOVE_PLAYLIST_TRACK, restore))
}

pub(super) fn set_track(
    project: &mut Project,
    id: PlaylistTrackId,
    field: PlaylistTrackField,
) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let track = &mut project.playlist.tracks[index];
    let previous = match field {
        PlaylistTrackField::Name(value) => {
            PlaylistTrackField::Name(std::mem::replace(&mut track.name, value))
        }
        PlaylistTrackField::Color(value) => {
            PlaylistTrackField::Color(std::mem::replace(&mut track.color, value))
        }
        PlaylistTrackField::Muted(value) => {
            PlaylistTrackField::Muted(std::mem::replace(&mut track.muted, value))
        }
        PlaylistTrackField::Height(value) => {
            PlaylistTrackField::Height(std::mem::replace(&mut track.height, value))
        }
        PlaylistTrackField::Mode(value) => {
            PlaylistTrackField::Mode(std::mem::replace(&mut track.mode, value))
        }
        PlaylistTrackField::MuteLocked(value) => {
            PlaylistTrackField::MuteLocked(std::mem::replace(&mut track.mute_locked, value))
        }
        PlaylistTrackField::Icon(value) => {
            PlaylistTrackField::Icon(std::mem::replace(&mut track.icon, value))
        }
        PlaylistTrackField::Grouped(value) => {
            PlaylistTrackField::Grouped(std::mem::replace(&mut track.grouped, value))
        }
    };
    Ok(Edit::SetPlaylistTrack {
        id,
        field: previous,
    })
}

pub(super) fn add_clips(project: &mut Project, clips: Vec<Clip>) -> Result<Edit, EditError> {
    check_references(project, &clips)?;
    let existing = project.playlist.clips.iter().map(|clip| clip.id);
    let ids: Vec<ClipId> = clips.iter().map(|clip| clip.id).collect();
    if let Some(id) = first_duplicate(existing, ids.iter().copied()) {
        return Err(EditError::DuplicateId(id.0));
    }
    project.playlist.clips.extend(clips);
    sort_clips(&mut project.playlist.clips);
    Ok(Edit::RemoveClips { ids })
}

pub(super) fn remove_clips(project: &mut Project, ids: Vec<ClipId>) -> Result<Edit, EditError> {
    let existing = project.playlist.clips.iter().map(|clip| clip.id);
    if let Some(id) = first_missing(existing, ids.iter().copied()) {
        return Err(EditError::ClipNotFound(id));
    }
    let doomed: HashSet<ClipId> = ids.into_iter().collect();
    let (removed, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut project.playlist.clips)
        .into_iter()
        .partition(|clip| doomed.contains(&clip.id));
    project.playlist.clips = kept;
    Ok(Edit::AddClips { clips: removed })
}

pub(super) fn replace_clips(project: &mut Project, clips: Vec<Clip>) -> Result<Edit, EditError> {
    check_references(project, &clips)?;
    let wanted = || clips.iter().map(|clip| clip.id);
    if let Some(id) = first_duplicate([], wanted()) {
        return Err(EditError::DuplicateId(id.0));
    }
    let existing = project.playlist.clips.iter().map(|clip| clip.id);
    if let Some(id) = first_missing(existing, wanted()) {
        return Err(EditError::ClipNotFound(id));
    }
    let mut incoming: HashMap<ClipId, Clip> =
        clips.into_iter().map(|clip| (clip.id, clip)).collect();
    let mut previous = Vec::with_capacity(incoming.len());
    for clip in &mut project.playlist.clips {
        if let Some(new) = incoming.remove(&clip.id) {
            previous.push(std::mem::replace(clip, new));
        }
    }
    sort_clips(&mut project.playlist.clips);
    Ok(Edit::ReplaceClips { clips: previous })
}

fn sort_markers(markers: &mut [TimeMarker]) {
    markers.sort_by_key(|marker| (marker.at, marker.id));
}

fn marker_position(project: &Project, id: MarkerId) -> Result<usize, EditError> {
    project
        .playlist
        .markers
        .iter()
        .position(|marker| marker.id == id)
        .ok_or(EditError::MarkerNotFound(id))
}

pub(super) fn add_marker(project: &mut Project, marker: TimeMarker) -> Result<Edit, EditError> {
    let id = marker.id;
    if marker_position(project, id).is_ok() {
        return Err(EditError::DuplicateId(id.0));
    }
    project.playlist.markers.push(marker);
    sort_markers(&mut project.playlist.markers);
    Ok(Edit::RemoveMarker { id })
}

pub(super) fn remove_marker(project: &mut Project, id: MarkerId) -> Result<Edit, EditError> {
    let index = marker_position(project, id)?;
    let marker = project.playlist.markers.remove(index);
    Ok(Edit::AddMarker { marker })
}

pub(super) fn set_marker(
    project: &mut Project,
    id: MarkerId,
    field: MarkerField,
) -> Result<Edit, EditError> {
    let index = marker_position(project, id)?;
    if let MarkerField::Signature(Some(signature)) = field
        && !signature.is_valid()
    {
        return Err(EditError::InvalidTimeSignature);
    }
    let marker = &mut project.playlist.markers[index];
    let previous = match field {
        MarkerField::Name(value) => MarkerField::Name(std::mem::replace(&mut marker.name, value)),
        MarkerField::At(value) => MarkerField::At(std::mem::replace(&mut marker.at, value)),
        MarkerField::Action(value) => {
            MarkerField::Action(std::mem::replace(&mut marker.action, value))
        }
        MarkerField::Signature(value) => {
            MarkerField::Signature(std::mem::replace(&mut marker.signature, value))
        }
    };
    sort_markers(&mut project.playlist.markers);
    Ok(Edit::SetMarker {
        id,
        field: previous,
    })
}

pub(super) fn set_loop_region(
    project: &mut Project,
    region: Option<LoopRegion>,
) -> Result<Edit, EditError> {
    if region.is_some_and(|region| region.end <= region.start) {
        return Err(EditError::EmptyLoopRegion);
    }
    let previous = std::mem::replace(&mut project.playlist.loop_region, region);
    Ok(Edit::SetLoopRegion { region: previous })
}
