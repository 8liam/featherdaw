//! Putting pitch-edited audio and its notes into a project.

use std::path::Path;

use studio_plugin::builtin::SYNTH_ID;
use studio_plugin::{ExpressionKind, ProcessorConfig, ProcessorId, ProcessorState};

use super::build::unique_name;
use super::types::{ChannelField, Edit};
use crate::config::{KEYS_PER_OCTAVE, MIDI_KEY_MAX};
use crate::error::EditError;
use crate::ids::{ChannelId, ClipId, PatternId, SampleId};
use crate::project::{
    Channel, ChannelKind, Clip, ClipSource, CurvePoint, Note, NoteCurves, NoteExpression, Pattern,
    PitchEdit, PitchSheet, Project, SampleRef, curve_from_samples,
};
use crate::time::{Tick, frames_per_tick};

/// A note heard in an audio file, in frames from the start of the file.
#[derive(Debug, Clone, PartialEq)]
pub struct HeardNote {
    /// First frame.
    pub start: usize,
    /// Frame after the last.
    pub end: usize,
    /// MIDI key.
    pub key: u8,
    /// 0 to 1.
    pub velocity: f32,
    /// How the pitch moves around `key`, in time order; empty for a steady
    /// note.
    pub bend: Vec<HeardBend>,
}

/// One point of a heard note's pitch.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeardBend {
    /// Frame from the start of the file.
    pub frame: usize,
    /// Semitones from the note's key.
    pub semitones: f32,
}

/// The channel an audio clip plays and the file behind it.
pub fn clip_file(project: &Project, id: ClipId) -> Result<(&Channel, &Path), EditError> {
    let clip = project.clip(id).ok_or(EditError::ClipNotFound(id))?;
    let ClipSource::Audio { channel, .. } = clip.source else {
        return Err(EditError::NotAudio(id));
    };
    let channel = project
        .channel(channel)
        .ok_or(EditError::ChannelNotFound(channel))?;
    let ChannelKind::AudioClip { sample } = channel.kind else {
        return Err(EditError::NotAudio(id));
    };
    let sample = project
        .sample(sample)
        .ok_or(EditError::SampleNotFound(sample))?;
    Ok((channel, &sample.path))
}

fn sample_at(project: &Project, path: &Path) -> Option<SampleId> {
    let mut samples = project.samples.iter();
    samples
        .find(|sample| sample.path == path)
        .map(|sample| sample.id)
}

/// The edit that saves `sheet`, the notes of the recording `source`, with a
/// clip whose sound does not change yet. `None` when it is saved already,
/// or when the clip plays neither `source` nor a render of it.
pub fn keep_pitch_edit(
    project: &Project,
    clip: ClipId,
    source: &Path,
    sheet: PitchSheet,
) -> Option<Edit> {
    let played = project.clip_sample(clip)?;
    let saved = project.pitch_edit(clip).map(|(edit, _)| edit);
    let plays_source = project
        .sample(played)
        .is_some_and(|sample| sample.path == source);
    let source = if plays_source {
        played
    } else {
        let recording = sample_at(project, source)?;
        saved.filter(|edit| edit.source == recording)?.source
    };
    let edit = PitchEdit {
        clip,
        source,
        played,
        sheet,
    };
    (saved != Some(&edit)).then_some(Edit::SetPitchEdit {
        clip,
        edit: Some(edit),
    })
}

/// The edits that make one audio clip play `path` in place of its file,
/// and the channel it then plays. The clip keeps its place, length and
/// settings, so the new file must run in step with the old one. Other clips
/// of the channel keep their sound: the clip then gets a copy of the
/// channel. `sheet`, the notes of the recording `source` that `path` was
/// rendered from, is saved with the clip. Only ids are allocated; apply the
/// edits as one batch.
pub fn swap_clip_file(
    project: &mut Project,
    id: ClipId,
    path: &Path,
    source: &Path,
    sheet: PitchSheet,
) -> Result<(Vec<Edit>, ChannelId), EditError> {
    let channel = clip_file(project, id)?.0.clone();
    let mut edits = Vec::new();
    let sample = match sample_at(project, path) {
        Some(sample) => sample,
        None => {
            let sample = project.allocate_sample_id();
            edits.push(Edit::AddSample {
                sample: SampleRef {
                    id: sample,
                    path: path.to_path_buf(),
                    relative_path: None,
                },
            });
            sample
        }
    };
    edits.push(Edit::SetPitchEdit {
        clip: id,
        edit: sample_at(project, source).map(|source| PitchEdit {
            clip: id,
            source,
            played: sample,
            sheet,
        }),
    });
    let kind = ChannelKind::AudioClip { sample };
    let shared = project.playlist.clips.iter().any(|clip| {
        clip.id != id
            && matches!(clip.source, ClipSource::Audio { channel: used, .. } if used == channel.id)
    });
    if !shared {
        edits.push(Edit::SetChannel {
            id: channel.id,
            field: ChannelField::Kind(kind),
        });
        return Ok((edits, channel.id));
    }
    let copy = Channel {
        id: project.allocate_channel_id(),
        name: unique_name(
            &channel.name,
            project.channels.iter().map(|other| other.name.as_str()),
        ),
        kind,
        ..channel
    };
    let new = copy.id;
    let mut clip = *project.clip(id).ok_or(EditError::ClipNotFound(id))?;
    if let ClipSource::Audio { channel, .. } = &mut clip.source {
        *channel = new;
    }
    edits.push(Edit::AddChannel {
        index: project
            .channel_index(channel.id)
            .map_or(project.channels.len(), |index| index + 1),
        channel: copy,
    });
    edits.push(Edit::ReplaceClips { clips: vec![clip] });
    Ok((edits, new))
}

/// `heard` on the timeline of a file: ticks from its first frame at the
/// project tempo, or from the start of `clip` as the clip plays it, with
/// its offset, stretch and pitch. Notes the clip does not play are left out,
/// and a clip that plays backwards is refused. Only ids are allocated.
pub fn place_heard_notes(
    project: &mut Project,
    clip: Option<ClipId>,
    sample_rate: u32,
    heard: &[HeardNote],
) -> Result<Vec<Note>, EditError> {
    let clip = clip
        .map(|id| project.clip(id).ok_or(EditError::ClipNotFound(id)))
        .transpose()?;
    let mut scale = 1.0 / frames_per_tick(sample_rate, project.tempo);
    let (mut offset, mut end, mut keys) = (0.0, f64::INFINITY, 0.0);
    if let Some(Clip {
        id,
        length,
        source:
            ClipSource::Audio {
                offset_frames,
                audio,
                ..
            },
        ..
    }) = clip
    {
        if audio.reverse {
            return Err(EditError::ReversedClip(*id));
        }
        scale *= audio.time_ratio(project.tempo);
        offset = *offset_frames as f64;
        end = length.0 as f64;
        keys = audio.speed(project.tempo).log2() * f64::from(KEYS_PER_OCTAVE);
    }
    let tick = |frame: usize| ((frame as f64 - offset) * scale).clamp(0.0, end).round() as u64;
    Ok(heard
        .iter()
        .filter_map(|note| {
            let (start, end) = (tick(note.start), tick(note.end));
            let key = (f64::from(note.key) + keys).round();
            if start >= end || !(0.0..=f64::from(MIDI_KEY_MAX)).contains(&key) {
                return None;
            }
            let bend: Vec<CurvePoint> = note
                .bend
                .iter()
                .map(|point| CurvePoint {
                    at: Tick(tick(point.frame).clamp(start, end) - start),
                    value: point.semitones,
                })
                .collect();
            Some(Note {
                id: project.allocate_note_id(),
                start: Tick(start),
                length: Tick(end - start),
                key: key as u8,
                velocity: note.velocity.clamp(0.0, 1.0),
                pan: 0.0,
                muted: false,
                expr: NoteExpression {
                    curves: NoteCurves {
                        bend: curve_from_samples(ExpressionKind::Bend, &bend),
                        ..NoteCurves::default()
                    }
                    .shared(),
                    ..NoteExpression::default()
                },
            })
        })
        .collect())
}

/// A pattern built from notes heard in audio.
#[derive(Debug, Clone, PartialEq)]
pub struct HeardPattern {
    /// Apply as one batch.
    pub edits: Vec<Edit>,
    /// The new pattern.
    pub pattern: PatternId,
    /// The channel that plays the notes.
    pub channel: ChannelId,
    /// Notes written.
    pub notes: usize,
}

/// A new pattern named `name` with the notes heard in a file of
/// `sample_rate`, on `channel` or a new synth channel. With `clip`, the
/// notes line up with the clip when the pattern starts where it does. Only
/// ids are allocated.
pub fn heard_pattern(
    project: &mut Project,
    name: &str,
    clip: Option<ClipId>,
    sample_rate: u32,
    heard: &[HeardNote],
    channel: Option<ChannelId>,
) -> Result<HeardPattern, EditError> {
    let notes = place_heard_notes(project, clip, sample_rate, heard)?;
    let mut edits = Vec::new();
    let channel = match channel {
        Some(id) => {
            let found = project.channel(id).ok_or(EditError::ChannelNotFound(id))?;
            if matches!(found.kind, ChannelKind::AudioClip { .. }) {
                return Err(EditError::NoPianoRoll(id));
            }
            id
        }
        None => {
            let id = project.allocate_channel_id();
            let synth = ProcessorConfig {
                processor: ProcessorId::new(SYNTH_ID),
                state: ProcessorState::default(),
                sandbox: None,
            };
            edits.push(Edit::AddChannel {
                channel: Channel::instrument(id, name, synth),
                index: project.channels.len(),
            });
            id
        }
    };
    let pattern = project.allocate_pattern_id();
    let index = project.patterns.len();
    edits.push(Edit::AddPattern {
        pattern: Pattern {
            name: name.to_owned(),
            ..Pattern::numbered(pattern, index + 1)
        },
        index,
    });
    let count = notes.len();
    edits.push(Edit::AddNotes {
        pattern,
        channel,
        notes,
    });
    Ok(HeardPattern {
        edits,
        pattern,
        channel,
        notes: count,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio_clip::{AudioClipParams, ClipStretch};
    use crate::edit::apply;
    use crate::project::{PitchNote, PitchSettings};
    use crate::time::Bpm;

    /// Clips 501 and 502 share one audio channel.
    fn project() -> Project {
        let mut project = Project::new_default();
        project.tempo = Bpm(120.0);
        let sample = project.allocate_sample_id();
        project.samples.push(SampleRef {
            id: sample,
            path: "/vox.wav".into(),
            relative_path: None,
        });
        let id = project.allocate_channel_id();
        let mut channel = Channel::sampler(id, "Vox");
        channel.kind = ChannelKind::AudioClip { sample };
        channel.volume = 0.4;
        project.channels.push(channel);
        let track = project.playlist.tracks[0].id;
        project.playlist.clips = [501, 502]
            .map(|clip| Clip {
                id: ClipId(clip),
                track,
                start: Tick(clip * 1000),
                length: Tick(384),
                source: ClipSource::Audio {
                    channel: id,
                    offset_frames: 24_000,
                    audio: AudioClipParams {
                        pitch_cents: 200,
                        stretch: ClipStretch::from_ratio(2.0),
                        ..Default::default()
                    },
                },
                muted: false,
            })
            .to_vec();
        project
    }

    fn apply_all(project: &mut Project, edits: Vec<Edit>) {
        for edit in edits {
            apply(project, edit).unwrap();
        }
    }

    fn file(project: &Project, clip: u64) -> &Path {
        clip_file(project, ClipId(clip)).unwrap().1
    }

    #[test]
    fn only_the_named_clip_plays_the_new_file() {
        let mut project = project();
        let before = *project.clip(ClipId(501)).unwrap();
        let sheet = PitchSheet {
            frames: 96_000,
            settings: PitchSettings::default(),
            notes: vec![PitchNote::unedited(0, 48_000, 57.0)],
        };
        let source = Path::new("/vox.wav");
        let new = Path::new("/new.wav");
        let (edits, channel) =
            swap_clip_file(&mut project, ClipId(501), new, source, sheet.clone()).unwrap();
        apply_all(&mut project, edits);
        assert_eq!(file(&project, 501), Path::new("/new.wav"));
        assert_eq!(file(&project, 502), Path::new("/vox.wav"));
        let copy = project.channel(channel).unwrap();
        assert_eq!((copy.name.as_str(), copy.volume), ("Vox #2", 0.4));
        let after = project.clip(ClipId(501)).unwrap();
        assert_eq!((after.start, after.length), (before.start, before.length));

        // The notes stay with the clip and with copies of it, but not with
        // the clip that still plays the recording.
        let (saved, recording) = project.pitch_edit(ClipId(501)).unwrap();
        assert_eq!((&saved.sheet, recording.path.as_path()), (&sheet, source));
        assert_eq!(project.pitch_edit(ClipId(502)), None);
        project.playlist.clips.push(Clip {
            id: ClipId(503),
            ..*after
        });
        assert_eq!(project.pitch_edit(ClipId(503)).unwrap().0.sheet, sheet);
        project.playlist.clips.pop();

        // New notes are saved without a render, once, and only for the
        // recording the clip came from.
        let mut higher = sheet.clone();
        higher.notes[0].shift = 2.0;
        assert_eq!(keep_pitch_edit(&project, ClipId(501), source, sheet), None);
        let other = Path::new("/other.wav");
        let refused = keep_pitch_edit(&project, ClipId(501), other, higher.clone());
        assert_eq!(refused, None);
        let edit = keep_pitch_edit(&project, ClipId(501), source, higher.clone()).unwrap();
        let undo = apply(&mut project, edit).unwrap();
        assert_eq!(project.pitch_edit(ClipId(501)).unwrap().0.sheet, higher);
        assert_eq!(file(&project, 501), new);
        apply(&mut project, undo).unwrap();

        // Alone on its channel now, so the channel stays.
        let count = project.channels.len();
        let newer = Path::new("/newer.wav");
        let (edits, same) =
            swap_clip_file(&mut project, ClipId(501), newer, source, higher).unwrap();
        apply_all(&mut project, edits);
        assert_eq!((same, project.channels.len()), (channel, count));
        assert_eq!(file(&project, 501), Path::new("/newer.wav"));
    }

    #[test]
    fn notes_follow_the_clip() {
        let mut project = project();
        let note = |start, end| HeardNote {
            start,
            end,
            key: 60,
            velocity: 0.5,
            bend: vec![
                HeardBend {
                    frame: start,
                    semitones: 0.0,
                },
                HeardBend {
                    frame: end,
                    semitones: 1.0,
                },
            ],
        };
        // 250 frames per tick at 120 BPM, twice as slow and half a second in.
        let heard = [
            note(0, 20_000),
            note(12_000, 36_000),
            note(48_000, 96_000),
            note(96_000, 99_000),
        ];
        let built =
            heard_pattern(&mut project, "Vox", Some(ClipId(501)), 48_000, &heard, None).unwrap();
        apply_all(&mut project, built.edits);
        assert_eq!(built.notes, 2);
        let lane = project.pattern(built.pattern).unwrap().lane(built.channel);
        let found: Vec<(u64, u64, u8)> = lane
            .unwrap()
            .notes
            .iter()
            .map(|note| (note.start.0, note.length.0, note.key))
            .collect();
        assert_eq!(found, [(0, 96, 62), (192, 192, 62)]);
        let curves = lane.unwrap().notes[1].expr.curves.clone().unwrap();
        let last = curves.bend.last().unwrap();
        assert_eq!((last.at, last.value), (Tick(192), 1.0));

        // Without the clip, ticks count from the file's start.
        let channel = built.channel;
        let built = heard_pattern(
            &mut project,
            "Vox",
            None,
            48_000,
            &heard[1..2],
            Some(channel),
        )
        .unwrap();
        assert_eq!(built.channel, channel);
        apply_all(&mut project, built.edits);
        let lane = project.pattern(built.pattern).unwrap().lane(channel);
        assert_eq!(lane.unwrap().notes[0].start, Tick(48));

        let audio = clip_file(&project, ClipId(501)).unwrap().0.id;
        assert_eq!(
            heard_pattern(&mut project, "Vox", None, 48_000, &heard, Some(audio)).unwrap_err(),
            EditError::NoPianoRoll(audio)
        );
        if let ClipSource::Audio { audio, .. } = &mut project.playlist.clips[0].source {
            audio.reverse = true;
        }
        assert_eq!(
            heard_pattern(&mut project, "Vox", Some(ClipId(501)), 48_000, &heard, None)
                .unwrap_err(),
            EditError::ReversedClip(ClipId(501))
        );
    }
}
