//! Project to MIDI: one pattern, or the whole arrangement.

use std::collections::{BTreeMap, HashSet};

use studio_core::rack::{channel_loop, loop_starts, played_start};
use studio_core::{
    ChannelId, ChannelKind, ChannelVoice, ClipSource, Note, Pattern, PatternId, PatternLane,
    Project, Tick,
};

use super::config::CHANNELS;
use super::types::{MidiNote, MidiPart, MidiSong};

/// What to export.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MidiScope {
    /// One pattern from its start.
    Pattern(PatternId),
    /// The playlist: every audible pattern clip, looped over its length.
    Song,
}

fn midi_note(start: Tick, length: Tick, key: u8, velocity: f32) -> MidiNote {
    MidiNote {
        start,
        length: Tick(length.0.max(1)),
        key,
        velocity,
    }
}

/// Builds parts in channel rack order, one per channel with notes.
fn parts(project: &Project, mut notes: BTreeMap<ChannelId, Vec<MidiNote>>) -> Vec<MidiPart> {
    project
        .channels
        .iter()
        .enumerate()
        .filter_map(|(index, channel)| {
            let mut notes = notes.remove(&channel.id)?;
            if notes.is_empty() {
                return None;
            }
            notes.sort_by_key(|note| (note.start, note.key));
            Some(MidiPart {
                name: channel.name.clone(),
                channel: (index % usize::from(CHANNELS)) as u8,
                notes,
            })
        })
        .collect()
}

/// The voice rules that time a channel's notes. A layer's children play its
/// notes, each with its own swing mix and time shift; the layer is one part,
/// so it takes the timing of its first child.
fn timing_voice(project: &Project, id: ChannelId) -> ChannelVoice {
    let Some(channel) = project.channel(id) else {
        return ChannelVoice::default();
    };
    channel
        .layer_children()
        .iter()
        .filter_map(|child| project.channel(*child))
        .find(|child| !matches!(child.kind, ChannelKind::Layer { .. }))
        .unwrap_or(channel)
        .voice
}

/// The notes `lane` plays in one pass of a pattern `length` long, each with
/// where it starts, as playback schedules it: a looped channel repeats its
/// first steps, swing and time shift move notes later, and notes past the
/// pattern's end stay out.
fn played_notes(
    project: &Project,
    lane: &PatternLane,
    length: Tick,
) -> impl Iterator<Item = (Tick, Note)> {
    let every = project
        .channel(lane.channel)
        .and_then(|channel| channel_loop(channel, length));
    let voice = timing_voice(project, lane.channel);
    lane.notes
        .iter()
        .filter(move |note| !note.muted && note.start < length)
        .flat_map(move |note| {
            loop_starts(note.start, every, length).map(move |start| {
                (
                    played_start(start, project.swing, voice, length),
                    note.clone(),
                )
            })
        })
}

fn pattern_notes(
    project: &Project,
    pattern: &Pattern,
    out: &mut BTreeMap<ChannelId, Vec<MidiNote>>,
) {
    let length = pattern.length_ticks(project.time_signature);
    for lane in &pattern.lanes {
        out.entry(lane.channel).or_default().extend(
            played_notes(project, lane, length)
                .map(|(start, note)| midi_note(start, note.length, note.key, note.velocity)),
        );
    }
}

fn song_notes(project: &Project, out: &mut BTreeMap<ChannelId, Vec<MidiNote>>) {
    let audible: HashSet<_> = project
        .playlist
        .tracks
        .iter()
        .filter(|track| !track.muted)
        .map(|track| track.id)
        .collect();
    for clip in &project.playlist.clips {
        let ClipSource::Pattern { pattern, offset } = clip.source else {
            continue;
        };
        if clip.muted || !audible.contains(&clip.track) {
            continue;
        }
        let Some(pattern) = project.pattern(pattern) else {
            continue;
        };
        let length = pattern.length_ticks(project.time_signature);
        let loop_length = length.0.max(1);
        let clip_end = clip.start.0.saturating_add(clip.length.0);
        // Pattern passes the clip window touches, as the scheduler loops them.
        let first_pass = offset.0 / loop_length;
        let last_pass = offset.0.saturating_add(clip.length.0) / loop_length;
        for lane in &pattern.lanes {
            let notes = out.entry(lane.channel).or_default();
            let played: Vec<_> = played_notes(project, lane, length).collect();
            for pass in first_pass..=last_pass {
                for (note_start, note) in &played {
                    let inner = pass * loop_length + note_start.0;
                    let Some(from_clip) = inner.checked_sub(offset.0) else {
                        continue;
                    };
                    let start = clip.start.0.saturating_add(from_clip);
                    if start >= clip_end {
                        continue;
                    }
                    let end = start.saturating_add(note.length.0).min(clip_end);
                    notes.push(midi_note(
                        Tick(start),
                        Tick(end - start),
                        note.key,
                        note.velocity,
                    ));
                }
            }
        }
    }
}

/// The notes of `scope` with the project tempo and time signature. `None`
/// when the pattern does not exist.
pub fn midi_song(project: &Project, scope: MidiScope) -> Option<MidiSong> {
    let mut notes = BTreeMap::new();
    match scope {
        MidiScope::Pattern(id) => pattern_notes(project, project.pattern(id)?, &mut notes),
        MidiScope::Song => song_notes(project, &mut notes),
    }
    Some(MidiSong {
        tempos: vec![(Tick::ZERO, project.tempo)],
        time_signature: Some(project.time_signature),
        parts: parts(project, notes),
    })
}
