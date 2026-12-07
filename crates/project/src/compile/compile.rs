//! Turns a project into the snapshot the engine plays.

use std::collections::{HashMap, HashSet};

use studio_core::{
    ChannelKind, ClipSource, DEFAULT_ROOT_KEY, MixerTrackIndex, PatternLength, Project,
    RenderChannel, RenderClip, RenderClipKind, RenderMixerTrack, RenderNote, RenderPattern,
    RenderSong, SamplePool, Snap, SnapRound, Tick, snap_tick, step_to_tick,
};

/// Builds the render snapshot of a project.
pub fn compile_song(project: &Project, pool: &SamplePool) -> RenderSong {
    let channel_indices: HashMap<_, _> = project
        .channels
        .iter()
        .enumerate()
        .map(|(index, channel)| (channel.id, index as u32))
        .collect();
    let pattern_indices: HashMap<_, _> = project
        .patterns
        .iter()
        .enumerate()
        .map(|(index, pattern)| (pattern.id, index as u32))
        .collect();
    let audible_tracks: HashSet<_> = project
        .playlist
        .tracks
        .iter()
        .filter(|track| !track.muted)
        .map(|track| track.id)
        .collect();
    let channels = project
        .channels
        .iter()
        .map(|channel| {
            let (sample, root_key) = match channel.kind {
                ChannelKind::Sampler { sample, root_key } => (sample, root_key),
                ChannelKind::AudioClip { sample } => (Some(sample), DEFAULT_ROOT_KEY),
            };
            RenderChannel {
                sample: sample.and_then(|id| pool.get(id)).cloned(),
                root_key,
                volume: channel.volume,
                pan: channel.pan,
                muted: channel.muted,
                mixer_track: channel.mixer_track.0,
            }
        })
        .collect();
    let patterns = project
        .patterns
        .iter()
        .map(|pattern| {
            let mut notes = Vec::new();
            let mut end = Tick::ZERO;
            for lane in &pattern.lanes {
                let Some(&channel) = channel_indices.get(&lane.channel) else {
                    continue;
                };
                for note in &lane.notes {
                    // Muting a note must preserve the length and timing of its pattern.
                    end = end.max(note.start.saturating_add(note.length));
                    if !note.muted {
                        notes.push(RenderNote {
                            start: note.start,
                            length: note.length,
                            channel,
                            key: note.key,
                            velocity: note.velocity,
                            pan: note.pan,
                        });
                    }
                }
            }
            notes.sort_by_key(|note| note.start);
            let length = match pattern.length {
                PatternLength::Steps(steps) => step_to_tick(u64::from(steps)),
                PatternLength::Auto => {
                    snap_tick(end, Snap::Bar, project.time_signature, SnapRound::Ceil)
                }
            };
            RenderPattern { length, notes }
        })
        .collect();
    let mut clips: Vec<_> = project
        .playlist
        .clips
        .iter()
        .filter(|clip| !clip.muted && audible_tracks.contains(&clip.track))
        .filter_map(|clip| {
            let kind = match clip.source {
                ClipSource::Pattern { pattern, offset } => RenderClipKind::Pattern {
                    pattern: *pattern_indices.get(&pattern)?,
                    offset,
                },
                ClipSource::Audio {
                    channel,
                    offset_frames,
                } => RenderClipKind::Audio {
                    channel: *channel_indices.get(&channel)?,
                    offset_frames,
                },
            };
            Some(RenderClip {
                start: clip.start,
                end: clip.start.saturating_add(clip.length),
                kind,
            })
        })
        .collect();
    clips.sort_by_key(|clip| clip.start);
    let song_length = clips
        .iter()
        .map(|clip| clip.end)
        .max()
        .unwrap_or(Tick::ZERO);

    RenderSong {
        tempo: project.tempo,
        channels,
        patterns,
        clips,
        mixer: compile_mixer(project),
        song_length,
    }
}

fn compile_mixer(project: &Project) -> Vec<RenderMixerTrack> {
    // Track numbers are used by channels, meters, and live controls.
    let mut mixer: Vec<_> = project
        .mixer
        .tracks
        .iter()
        .map(|track| RenderMixerTrack {
            volume: track.volume,
            pan: track.pan,
            muted: track.muted,
            solo: track.solo,
            route_to: track.route_to.0,
        })
        .collect();
    let master = MixerTrackIndex::MASTER.0;
    if let Some(track) = mixer.first_mut() {
        track.route_to = master;
    }
    for (index, track) in mixer.iter_mut().enumerate().skip(1) {
        let route = &mut track.route_to;
        if usize::from(*route) >= project.mixer.tracks.len() {
            tracing::warn!(
                track = index,
                target = *route,
                "invalid mixer route sent to master"
            );
            *route = master;
        }
    }
    // Walk each chain once. Reaching a track in the current walk closes a cycle.
    let mut walks = vec![0; mixer.len()];
    for start in 1..mixer.len() {
        let mut index = start;
        while index != usize::from(master) && walks[index] == 0 {
            walks[index] = start;
            let next = usize::from(mixer[index].route_to);
            if walks[next] == start {
                tracing::warn!(
                    track = index,
                    target = next,
                    "cyclic mixer route sent to master"
                );
                mixer[index].route_to = master;
                break;
            }
            index = next;
        }
    }
    mixer
}

#[cfg(test)]
mod tests;
