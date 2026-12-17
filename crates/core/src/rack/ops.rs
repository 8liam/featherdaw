//! Clone channels, fill steps and route channels to free mixer inserts.

use std::num::NonZeroU32;

use crate::config::{
    CLONED_CHANNEL_SUFFIX, DEFAULT_ROOT_KEY, MAX_CHANNELS, MAX_MIXER_TRACKS, MIDI_KEY_MAX,
};
use crate::edit::Edit;
use crate::error::EditError;
use crate::ids::{ChannelId, MixerTrackIndex, PatternId};
use crate::project::{ChannelKind, Note, NoteExpression, Pattern, Project};
use crate::time::{TimeSignature, step_to_tick, ticks_per_step};

use super::steps::{lane_key, step_index};

/// Every how many steps a fill turns a step on, from step 0.
pub type FillEvery = NonZeroU32;

/// The key a channel's steps play on: a sampler's root key, otherwise the
/// default root key.
pub fn channel_root_key(kind: &ChannelKind) -> u8 {
    match *kind {
        ChannelKind::Sampler { root_key, .. } => root_key.min(MIDI_KEY_MAX),
        ChannelKind::AudioClip { .. }
        | ChannelKind::Instrument { .. }
        | ChannelKind::Layer { .. } => DEFAULT_ROOT_KEY,
    }
}

/// Steps in a pattern at `signature`, rounded up to whole steps.
pub fn pattern_steps(pattern: &Pattern, signature: TimeSignature) -> u32 {
    let steps = pattern
        .length_ticks(signature)
        .0
        .div_ceil(ticks_per_step().0);
    u32::try_from(steps).unwrap_or(u32::MAX)
}

/// Edits that clone `ids` with their notes in every pattern. Each clone
/// goes right below the last channel cloned before it and gets new ids from
/// the project's counter. Returns the edits and the new channel ids in rack
/// order.
pub fn clone_channels(
    project: &mut Project,
    ids: &[ChannelId],
) -> Result<(Vec<Edit>, Vec<ChannelId>), EditError> {
    if let Some(missing) = ids.iter().find(|id| project.channel(**id).is_none()) {
        return Err(EditError::ChannelNotFound(*missing));
    }
    let sources = project
        .channels
        .iter()
        .enumerate()
        .filter(|(_, channel)| ids.contains(&channel.id))
        .map(|(index, channel)| {
            let lanes = project
                .patterns
                .iter()
                .filter_map(|pattern| {
                    pattern
                        .lane(channel.id)
                        .map(|lane| (pattern.id, lane.notes.clone()))
                })
                .collect::<Vec<_>>();
            (index, channel.clone(), lanes)
        })
        .collect::<Vec<_>>();
    if project.channels.len() + sources.len() > MAX_CHANNELS {
        return Err(EditError::LimitReached);
    }
    let mut edits = Vec::new();
    let mut cloned = Vec::with_capacity(sources.len());
    for (offset, (index, mut channel, lanes)) in sources.into_iter().enumerate() {
        let id = project.allocate_channel_id();
        cloned.push(id);
        channel.id = id;
        channel.name.push_str(CLONED_CHANNEL_SUFFIX);
        edits.push(Edit::AddChannel {
            channel,
            index: index + offset + 1,
        });
        for (pattern, mut notes) in lanes {
            for note in &mut notes {
                note.id = project.allocate_note_id();
            }
            edits.push(Edit::AddNotes {
                pattern,
                channel: id,
                notes,
            });
        }
    }
    Ok((edits, cloned))
}

/// Edits that replace the steps of one lane with a step every `every`
/// steps from step `offset`, as FL's "Fill each N steps". Notes that are not
/// plain steps stay. New steps get `velocity` and play on the lane's key.
pub fn fill_steps(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    every: FillEvery,
    offset: u32,
    velocity: f32,
) -> Result<Vec<Edit>, EditError> {
    fill_steps_on(project, pattern, channel, every, offset, velocity, None)
}

/// `fill_steps` on `key` when one is given: the new steps play it and only
/// steps on it are replaced, so one drum kit channel can hold a kick lane on
/// one key and a snare lane on another. `None` is the lane's key.
pub fn fill_steps_on(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    every: FillEvery,
    offset: u32,
    velocity: f32,
    key: Option<u8>,
) -> Result<Vec<Edit>, EditError> {
    let root = channel_root_key(
        &project
            .channel(channel)
            .ok_or(EditError::ChannelNotFound(channel))?
            .kind,
    );
    let found = project
        .pattern(pattern)
        .ok_or(EditError::PatternNotFound(pattern))?;
    let count = pattern_steps(found, project.time_signature);
    let notes = found.lane(channel).map_or(&[][..], |lane| &lane.notes);
    let key = key.map_or_else(|| lane_key(notes, root), |key| key.min(MIDI_KEY_MAX));
    let removed = notes
        .iter()
        .filter(|note| step_index(note, key).is_some())
        .map(|note| note.id)
        .collect::<Vec<_>>();
    let added = (offset..count)
        .step_by(every.get() as usize)
        .map(|step| Note {
            id: project.allocate_note_id(),
            start: step_to_tick(u64::from(step)),
            length: ticks_per_step(),
            key,
            velocity,
            pan: 0.0,
            muted: false,
            expr: NoteExpression::default(),
        })
        .collect::<Vec<_>>();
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
    Ok(edits)
}

/// Pairs each of `ids`, in rack order, with a mixer insert no channel feeds
/// yet, lowest first, as FL's "Assign to free mixer track".
pub fn free_track_routes(
    project: &Project,
    ids: &[ChannelId],
) -> Result<Vec<(ChannelId, MixerTrackIndex)>, EditError> {
    if let Some(missing) = ids.iter().find(|id| project.channel(**id).is_none()) {
        return Err(EditError::ChannelNotFound(*missing));
    }
    let channels = project
        .channels
        .iter()
        .filter(|channel| ids.contains(&channel.id))
        .map(|channel| channel.id)
        .collect::<Vec<_>>();
    let mut used = [false; MAX_MIXER_TRACKS];
    for channel in &project.channels {
        if let Some(slot) = used.get_mut(usize::from(channel.mixer_track.0)) {
            *slot = true;
        }
    }
    let free = (1..project.mixer.tracks.len().min(MAX_MIXER_TRACKS))
        .filter(|&index| !used[index])
        .filter_map(|index| u16::try_from(index).ok().map(MixerTrackIndex))
        .take(channels.len())
        .collect::<Vec<_>>();
    if free.len() < channels.len() {
        return Err(EditError::NoFreeMixerTrack);
    }
    Ok(channels.into_iter().zip(free).collect())
}
