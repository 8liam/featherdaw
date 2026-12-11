//! Playlist track and clip commands.

use std::path::Path;

use studio_core::{
    Channel, ChannelField, ChannelKind, Clip, ClipId, ClipSource, Edit, MixerTrackIndex,
    PlaylistTrack, PlaylistTrackField, PlaylistTrackId, Project, Tick,
};

use super::samples::{audio_length, sample_for};
use super::types::{AudioProbes, Built};
use super::validate;
use crate::command::{ClipMove, PatternClipSpec, PlaylistTrackSetting};
use crate::config::CLIPS_FIELD;
use crate::error::ControlError;
use crate::view::Response;

pub(super) fn add_track(
    project: &mut Project,
    name: Option<String>,
) -> Result<Built, ControlError> {
    let id = project.allocate_playlist_track_id();
    let index = project.playlist.tracks.len();
    let mut track = PlaylistTrack::numbered(id, index + 1);
    if let Some(name) = name {
        track.name = name;
    }
    let edits = vec![Edit::AddPlaylistTrack { track, index }];
    Ok(Built::new(edits, Response::TrackAdded { track: id }))
}

pub(super) fn set_track(
    project: &Project,
    id: PlaylistTrackId,
    setting: PlaylistTrackSetting,
) -> Result<Built, ControlError> {
    validate::track(project, id)?;
    let field = match setting {
        PlaylistTrackSetting::Name(name) => PlaylistTrackField::Name(name),
        PlaylistTrackSetting::Color(color) => PlaylistTrackField::Color(color),
        PlaylistTrackSetting::Muted(muted) => PlaylistTrackField::Muted(muted),
    };
    Ok(Built::done(vec![Edit::SetPlaylistTrack { id, field }]))
}

pub(super) fn place_patterns(
    project: &mut Project,
    specs: &[PatternClipSpec],
) -> Result<Built, ControlError> {
    let mut clips = Vec::with_capacity(specs.len());
    for (index, spec) in specs.iter().enumerate() {
        validate::track(project, spec.track)?;
        let pattern = validate::pattern(project, spec.pattern)?;
        let length = match spec.length {
            Some(length) => {
                validate::length(length).map_err(|error| error.at(CLIPS_FIELD, index))?
            }
            None => pattern.length_ticks(project.time_signature),
        };
        clips.push(Clip {
            id: project.allocate_clip_id(),
            track: spec.track,
            start: spec.start,
            length,
            source: ClipSource::Pattern {
                pattern: spec.pattern,
                offset: Tick::ZERO,
            },
            muted: false,
        });
    }
    let response = Response::ClipsPlaced {
        clips: clips.iter().map(|clip| clip.id).collect(),
    };
    Ok(Built::new(vec![Edit::AddClips { clips }], response))
}

/// The audio clip channel for a sample: an existing one, rerouted if asked,
/// or a new one.
fn audio_channel(
    project: &mut Project,
    path: &Path,
    route: Option<MixerTrackIndex>,
    edits: &mut Vec<Edit>,
) -> Result<(studio_core::ChannelId, studio_core::SampleId), ControlError> {
    if let Some(track) = route {
        validate::mixer_track(project, track)?;
    }
    let sample = sample_for(project, path, edits)?;
    let existing = project.channels.iter().find(
        |channel| matches!(channel.kind, ChannelKind::AudioClip { sample: used } if used == sample),
    );
    if let Some(channel) = existing {
        let id = channel.id;
        if let Some(track) = route.filter(|track| *track != channel.mixer_track) {
            edits.push(Edit::SetChannel {
                id,
                field: ChannelField::MixerTrack(track),
            });
        }
        return Ok((id, sample));
    }
    let id = project.allocate_channel_id();
    let name = path
        .file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy();
    let mut channel = Channel::sampler(id, name);
    channel.kind = ChannelKind::AudioClip { sample };
    channel.mixer_track = route.unwrap_or(MixerTrackIndex::MASTER);
    edits.push(Edit::AddChannel {
        channel,
        index: project.channels.len(),
    });
    Ok((id, sample))
}

pub(super) fn place_audio(
    project: &mut Project,
    track: PlaylistTrackId,
    path: &Path,
    start: Tick,
    length: Option<Tick>,
    route: Option<MixerTrackIndex>,
    probes: &AudioProbes,
) -> Result<Built, ControlError> {
    validate::track(project, track)?;
    let length = match length {
        Some(length) => validate::length(length)?,
        None => {
            crate::apply::check_sample_path(path)?;
            audio_length(project, path, probes)?
        }
    };
    let mut edits = Vec::new();
    let (channel, sample) = audio_channel(project, path, route, &mut edits)?;
    let clip = Clip {
        id: project.allocate_clip_id(),
        track,
        start,
        length,
        source: ClipSource::Audio {
            channel,
            offset_frames: 0,
        },
        muted: false,
    };
    let response = Response::AudioClipPlaced {
        clip: clip.id,
        channel,
        sample,
        length,
    };
    edits.push(Edit::AddClips { clips: vec![clip] });
    Ok(Built::new(edits, response))
}

pub(super) fn move_clips(project: &Project, moves: &[ClipMove]) -> Result<Built, ControlError> {
    let mut clips = Vec::with_capacity(moves.len());
    for movement in moves {
        let mut clip = *project
            .clip(movement.clip)
            .ok_or(studio_core::EditError::ClipNotFound(movement.clip))?;
        clip.start = movement.start;
        if let Some(track) = movement.track {
            validate::track(project, track)?;
            clip.track = track;
        }
        clips.push(clip);
    }
    Ok(Built::done(vec![Edit::ReplaceClips { clips }]))
}

pub(super) fn delete_clips(project: &Project, ids: Vec<ClipId>) -> Result<Built, ControlError> {
    if let Some(missing) = ids.iter().find(|id| project.clip(**id).is_none()) {
        return Err(studio_core::EditError::ClipNotFound(*missing).into());
    }
    Ok(Built::done(vec![Edit::RemoveClips { ids }]))
}
