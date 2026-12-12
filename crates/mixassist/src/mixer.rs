//! Mixer lookups shared by the mix assistant and the set builder.

use studio_control::Response;
use studio_core::{ChannelId, EffectSlotId, MixerTrackIndex, PlaylistTrackId, Project, Tick};

use crate::error::MixError;

/// Inserts no channel feeds, no track routes or sends to, with no effects.
pub(crate) fn free_inserts(project: &Project) -> Vec<MixerTrackIndex> {
    let tracks = &project.mixer.tracks;
    (1..tracks.len())
        .filter_map(|index| u16::try_from(index).ok().map(MixerTrackIndex))
        .filter(|index| {
            let fed = project
                .channels
                .iter()
                .any(|channel| channel.mixer_track == *index);
            let targeted = tracks.iter().enumerate().any(|(other, track)| {
                other != usize::from(index.0)
                    && (track.route_to == *index
                        || track.sends.iter().any(|send| send.to == *index))
            });
            let busy = project
                .mixer_track(*index)
                .is_some_and(|track| !track.effects.is_empty());
            !fed && !targeted && !busy
        })
        .collect()
}

/// The first effect slot on `track` that runs `processor`.
pub(crate) fn find_effect(
    project: &Project,
    track: MixerTrackIndex,
    processor: &str,
) -> Option<EffectSlotId> {
    project.mixer_track(track).and_then(|strip| {
        strip
            .effects
            .iter()
            .find(|slot| slot.processor.processor.0 == processor)
            .map(|slot| slot.id)
    })
}

/// The playlist track a command created.
pub(crate) fn track_added(response: Response) -> Result<PlaylistTrackId, MixError> {
    match response {
        Response::TrackAdded { track } => Ok(track),
        _ => Err(MixError::UnexpectedResponse("add_playlist_track")),
    }
}

/// The effect slot a command created.
pub(crate) fn effect_added(response: Response) -> Result<EffectSlotId, MixError> {
    match response {
        Response::EffectAdded { slot } => Ok(slot),
        _ => Err(MixError::UnexpectedResponse("add_effect")),
    }
}

/// The channel and length of a placed audio clip.
pub(crate) fn audio_placed(response: Response) -> Result<(ChannelId, Tick), MixError> {
    match response {
        Response::AudioClipPlaced {
            channel, length, ..
        } => Ok((channel, length)),
        _ => Err(MixError::UnexpectedResponse("place_audio_clip")),
    }
}
