//! Edit builders shared by the editors and the control API, so both make
//! the same change for the same request.

use std::collections::HashMap;

use crate::config::{FIRST_UNIQUE_NUMBER, MARKER_NAME_PREFIX, MIDI_KEY_MAX, UNIQUE_NAME_SEPARATOR};
use crate::error::EditError;
use crate::ids::{ClipId, MarkerId, PatternId, PlaylistTrackId};
use crate::project::{ClipSource, Note, PlaylistTrack, Project, TimeMarker};
use crate::time::Tick;

use super::types::{Edit, PlaylistTrackField};

/// `base` followed by the first copy number no name in `taken` uses, as in
/// "Pattern 1 #2".
pub fn unique_name<'a>(base: &str, taken: impl IntoIterator<Item = &'a str> + Clone) -> String {
    let stem = base
        .rsplit_once(UNIQUE_NAME_SEPARATOR)
        .filter(|(_, number)| !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit()))
        .map_or(base, |(stem, _)| stem);
    (FIRST_UNIQUE_NUMBER..)
        .map(|number| format!("{stem}{UNIQUE_NAME_SEPARATOR}{number}"))
        .find(|name| !taken.clone().into_iter().any(|used| used == name))
        .unwrap_or_else(|| base.to_owned())
}

/// What a clip plays, without the offset: clips with the same key share a
/// copy.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum SourceKey {
    Pattern(crate::ids::PatternId),
    Audio(crate::ids::ChannelId),
    Automation(crate::ids::AutomationId),
}

impl SourceKey {
    /// `source` with its pattern, channel or envelope swapped for this one,
    /// keeping the offset. Unchanged when the kinds differ.
    fn retarget(self, source: ClipSource) -> ClipSource {
        match (source, self) {
            (ClipSource::Pattern { offset, .. }, Self::Pattern(pattern)) => {
                ClipSource::Pattern { pattern, offset }
            }
            (
                ClipSource::Audio {
                    offset_frames,
                    audio,
                    ..
                },
                Self::Audio(channel),
            ) => ClipSource::Audio {
                channel,
                offset_frames,
                audio,
            },
            (ClipSource::Automation { offset, .. }, Self::Automation(automation)) => {
                ClipSource::Automation { automation, offset }
            }
            (source, _) => source,
        }
    }

    fn of(source: ClipSource) -> Self {
        match source {
            ClipSource::Pattern { pattern, .. } => Self::Pattern(pattern),
            ClipSource::Audio { channel, .. } => Self::Audio(channel),
            ClipSource::Automation { automation, .. } => Self::Automation(automation),
        }
    }
}

/// FL Studio's "Make unique": copies each pattern, audio channel or
/// automation envelope the clips use, once per source, and points the clips
/// at the copies. Copies sit right after their original. Only ids are
/// allocated; apply the returned edits as one batch.
pub fn make_unique(project: &mut Project, clips: &[ClipId]) -> Result<Vec<Edit>, EditError> {
    let mut targets = Vec::with_capacity(clips.len());
    for id in clips {
        targets.push(*project.clip(*id).ok_or(EditError::ClipNotFound(*id))?);
    }
    let mut copies: HashMap<SourceKey, SourceKey> = HashMap::new();
    let mut edits = Vec::new();
    for clip in &targets {
        let key = SourceKey::of(clip.source);
        if copies.contains_key(&key) {
            continue;
        }
        let copy = match key {
            SourceKey::Pattern(id) => {
                let index = project
                    .pattern_index(id)
                    .ok_or(EditError::PatternNotFound(id))?;
                let mut pattern = project.patterns[index].clone();
                pattern.name = unique_name(
                    &pattern.name,
                    project.patterns.iter().map(|p| p.name.as_str()),
                );
                pattern.id = project.allocate_pattern_id();
                for lane in &mut pattern.lanes {
                    for note in &mut lane.notes {
                        note.id = project.allocate_note_id();
                    }
                }
                let new = pattern.id;
                edits.push(Edit::AddPattern {
                    pattern,
                    index: index + 1,
                });
                SourceKey::Pattern(new)
            }
            SourceKey::Audio(id) => {
                let index = project
                    .channel_index(id)
                    .ok_or(EditError::ChannelNotFound(id))?;
                let mut channel = project.channels[index].clone();
                channel.name = unique_name(
                    &channel.name,
                    project.channels.iter().map(|c| c.name.as_str()),
                );
                channel.id = project.allocate_channel_id();
                let new = channel.id;
                edits.push(Edit::AddChannel {
                    channel,
                    index: index + 1,
                });
                SourceKey::Audio(new)
            }
            SourceKey::Automation(id) => {
                let index = project
                    .automation_index(id)
                    .ok_or(EditError::AutomationNotFound(id))?;
                let mut automation = project.automation[index].clone();
                automation.name = unique_name(
                    &automation.name,
                    project.automation.iter().map(|a| a.name.as_str()),
                );
                automation.id = project.allocate_automation_id();
                let new = automation.id;
                edits.push(Edit::AddAutomation {
                    automation,
                    index: index + 1,
                });
                SourceKey::Automation(new)
            }
        };
        copies.insert(key, copy);
    }
    let replaced: Vec<_> = targets
        .into_iter()
        .filter_map(|mut clip| {
            clip.source = copies
                .get(&SourceKey::of(clip.source))?
                .retarget(clip.source);
            Some(clip)
        })
        .collect();
    if !replaced.is_empty() {
        edits.push(Edit::ReplaceClips { clips: replaced });
    }
    Ok(edits)
}

/// FL Studio's solo on the playlist track `id`: every other track without
/// a mute lock is muted and `id` is unmuted. When that is already the case
/// the solo is undone and every unlocked track is unmuted. A locked `id`
/// solos too, but only the others change.
pub fn solo_playlist_track(project: &Project, id: PlaylistTrackId) -> Result<Vec<Edit>, EditError> {
    solo_playlist_tracks(project, &[id])
}

/// [`solo_playlist_track`] for several tracks at once, such as a group.
pub fn solo_playlist_tracks(
    project: &Project,
    ids: &[PlaylistTrackId],
) -> Result<Vec<Edit>, EditError> {
    let tracks = &project.playlist.tracks;
    if let Some(missing) = ids.iter().find(|id| project.track(**id).is_none()) {
        return Err(EditError::TrackNotFound(*missing));
    }
    let soloed = tracks
        .iter()
        .filter(|track| !track.mute_locked)
        .all(|track| track.muted != ids.contains(&track.id));
    Ok(tracks
        .iter()
        .filter(|track| !track.mute_locked)
        .filter_map(|track| {
            let muted = !soloed && !ids.contains(&track.id);
            (track.muted != muted).then_some(Edit::SetPlaylistTrack {
                id: track.id,
                field: PlaylistTrackField::Muted(muted),
            })
        })
        .collect())
}

/// The rows of the group that row `row` belongs to: the nearest track at
/// or above it that is not grouped, and the grouped tracks right below.
pub fn playlist_track_group(project: &Project, row: usize) -> std::ops::Range<usize> {
    let tracks = &project.playlist.tracks;
    if row >= tracks.len() {
        return row..row;
    }
    let start = (0..=row)
        .rev()
        .find(|index| !tracks[*index].grouped)
        .unwrap_or(0);
    let end = (start + 1..tracks.len())
        .find(|index| !tracks[*index].grouped)
        .unwrap_or(tracks.len());
    start..end
}

/// FL Studio's picker "Transpose": every note of `pattern` moved by
/// `semitones`, held inside the MIDI key range. No edits when nothing moves.
pub fn transpose_pattern(
    project: &Project,
    pattern: PatternId,
    semitones: i8,
) -> Result<Vec<Edit>, EditError> {
    let found = project
        .pattern(pattern)
        .ok_or(EditError::PatternNotFound(pattern))?;
    Ok(found
        .lanes
        .iter()
        .filter_map(|lane| {
            let notes: Vec<_> = lane
                .notes
                .iter()
                .map(|note| Note {
                    key: note.key.saturating_add_signed(semitones).min(MIDI_KEY_MAX),
                    ..note.clone()
                })
                .collect();
            (notes != lane.notes).then_some(Edit::ReplaceNotes {
                pattern,
                channel: lane.channel,
                notes,
            })
        })
        .collect())
}

/// FL Studio's "Auto name": names and colors track `id` after the first
/// clip on it. No edits when the track has no clips.
pub fn auto_name_playlist_track(
    project: &Project,
    id: PlaylistTrackId,
) -> Result<Vec<Edit>, EditError> {
    let track = project.track(id).ok_or(EditError::TrackNotFound(id))?;
    let first = project
        .playlist
        .clips
        .iter()
        .filter(|clip| clip.track == id)
        .min_by_key(|clip| (clip.start, clip.id));
    let Some(clip) = first else {
        return Ok(Vec::new());
    };
    let named = match clip.source {
        ClipSource::Pattern { pattern, .. } => {
            project.pattern(pattern).map(|p| (p.name.clone(), p.color))
        }
        ClipSource::Audio { channel, .. } => {
            project.channel(channel).map(|c| (c.name.clone(), c.color))
        }
        ClipSource::Automation { automation, .. } => project
            .automation
            .iter()
            .find(|a| a.id == automation)
            .map(|a| (a.name.clone(), a.color)),
    };
    let Some((name, color)) = named else {
        return Ok(Vec::new());
    };
    let mut edits = Vec::new();
    if track.name != name {
        edits.push(Edit::SetPlaylistTrack {
            id,
            field: PlaylistTrackField::Name(name),
        });
    }
    if track.color != color {
        edits.push(Edit::SetPlaylistTrack {
            id,
            field: PlaylistTrackField::Color(color),
        });
    }
    Ok(edits)
}

/// A new playlist track inserted at row `index`, named `name` or numbered
/// after its row.
pub fn insert_playlist_track(
    project: &mut Project,
    index: usize,
    name: Option<String>,
) -> Result<(PlaylistTrackId, Edit), EditError> {
    if index > project.playlist.tracks.len() {
        return Err(EditError::IndexOutOfRange(index));
    }
    let id = project.allocate_playlist_track_id();
    let mut track = PlaylistTrack::numbered(id, index + 1);
    if let Some(name) = name {
        track.name = name;
    }
    Ok((id, Edit::AddPlaylistTrack { track, index }))
}

/// A copy of track `id` inserted below it, as FL Studio's "Clone track":
/// same name, color, height and mode, with copies of its clips. Returns the
/// new track id and the edits to apply as one step.
pub fn clone_playlist_track(
    project: &mut Project,
    id: PlaylistTrackId,
) -> Result<(PlaylistTrackId, Vec<Edit>), EditError> {
    let index = project
        .track_index(id)
        .ok_or(EditError::TrackNotFound(id))?;
    let source = project.playlist.tracks[index].clone();
    let copy = project.allocate_playlist_track_id();
    let track = PlaylistTrack { id: copy, ..source };
    let mut edits = vec![Edit::AddPlaylistTrack {
        track,
        index: index + 1,
    }];
    let originals: Vec<_> = project
        .playlist
        .clips
        .iter()
        .filter(|clip| clip.track == id)
        .copied()
        .collect();
    let clips: Vec<_> = originals
        .into_iter()
        .map(|mut clip| {
            clip.id = project.allocate_clip_id();
            clip.track = copy;
            clip
        })
        .collect();
    if !clips.is_empty() {
        edits.push(Edit::AddClips { clips });
    }
    Ok((copy, edits))
}

/// A new time marker at `at`, named `name` or numbered after the markers
/// already there.
pub fn new_marker(project: &mut Project, at: Tick, name: Option<String>) -> (MarkerId, Edit) {
    let id = project.allocate_marker_id();
    let name = name.unwrap_or_else(|| {
        format!(
            "{MARKER_NAME_PREFIX} {}",
            project.playlist.markers.len() + 1
        )
    });
    (
        id,
        Edit::AddMarker {
            marker: TimeMarker {
                id,
                at,
                name,
                action: crate::MarkerAction::None,
                signature: None,
            },
        },
    )
}
