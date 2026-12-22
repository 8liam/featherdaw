#![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

use std::sync::Arc;

use studio_core::{
    Bpm, ChannelKind, Clip, ClipId, ClipSource, EngineCommand, EngineControl, Note, NoteExpression,
    NoteId, PatternLane, PatternLength, PlayMode, Project, SampleBuffer, SampleId, SamplePool,
    Tick, TimeSignature,
};
use studio_engine::Renderer;
use studio_engine::config::MAX_BLOCK_FRAMES;

use super::*;

fn note(id: u64, start: u64, length: u64, key: u8, velocity: f32) -> Note {
    Note {
        id: NoteId(id),
        start: Tick(start),
        length: Tick(length),
        key,
        velocity,
        pan: 0.0,
        muted: false,
        expr: NoteExpression::default(),
    }
}

/// A project whose first pattern holds `notes` on its first two channels.
fn project_with(first: Vec<Note>, second: Vec<Note>) -> Project {
    let mut project = Project::new_default();
    assert!(project.channels.len() >= 2, "template has two channels");
    let a = project.channels[0].id;
    let b = project.channels[1].id;
    let pattern = &mut project.patterns[0];
    pattern.lanes = vec![
        PatternLane {
            channel: a,
            notes: first,
        },
        PatternLane {
            channel: b,
            notes: second,
        },
    ];
    pattern.lanes.sort_by_key(|lane| lane.channel);
    project
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5 / 127.0 + f32::EPSILON
}

#[test]
fn export_then_import_keeps_every_note() {
    let first = vec![
        note(1, 0, 96, 60, 0.8),
        note(2, 96, 48, 64, 0.5),
        note(3, 96, 200, 67, 1.0),
    ];
    let second = vec![note(4, 24, 24, 36, 0.25), note(5, 384, 1, 38, 0.01)];
    let mut project = project_with(first.clone(), second.clone());
    project.tempo = Bpm(93.5);
    project.time_signature = TimeSignature {
        numerator: 7,
        denominator: 8,
    };
    let pattern = project.patterns[0].id;
    let song = midi_song(&project, MidiScope::Pattern(pattern)).unwrap();
    let bytes = write_midi(&file_from_song(&song));
    let file = parse_midi(&bytes).unwrap();
    assert_eq!(file.format, MidiFormat::Multi);
    assert_eq!(file.ppq, config::EXPORT_PPQ);
    assert_eq!(file.tracks.len(), 3, "tempo track plus one per channel");
    let back = song_from_file(&file);
    assert!((back.tempo().0 - 93.5).abs() < 0.01);
    assert_eq!(back.time_signature, Some(project.time_signature));
    assert_eq!(back.parts.len(), 2);
    for (part, expected) in back.parts.iter().zip([&first, &second]) {
        assert_eq!(part.notes.len(), expected.len());
        for (got, want) in part.notes.iter().zip(expected.iter()) {
            assert_eq!(got.start, want.start);
            assert_eq!(got.length, want.length);
            assert_eq!(got.key, want.key);
            assert!(close(got.velocity, want.velocity), "{got:?} vs {want:?}");
        }
    }
    assert_eq!(back.parts[0].name, project.channels[0].name);
}

#[test]
fn export_skips_muted_notes() {
    let mut muted = note(2, 0, 96, 62, 0.5);
    muted.muted = true;
    let project = project_with(vec![note(1, 0, 96, 60, 0.5), muted], Vec::new());
    let song = midi_song(&project, MidiScope::Pattern(project.patterns[0].id)).unwrap();
    assert_eq!(song.note_count(), 1);
    assert!(midi_song(&project, MidiScope::Pattern(studio_core::PatternId(9999))).is_none());
}

#[test]
fn song_export_loops_patterns_and_honours_offset_and_mute() {
    let mut project = project_with(vec![note(1, 0, 96, 60, 0.5)], Vec::new());
    let pattern = &mut project.patterns[0];
    pattern.length = PatternLength::Steps(16);
    let pattern = pattern.id;
    let track = project.playlist.tracks[0].id;
    let bar = 384;
    project.playlist.clips = vec![
        // Two bars of a one bar pattern: the note plays twice.
        Clip {
            id: ClipId(900),
            track,
            start: Tick(0),
            length: Tick(2 * bar),
            source: ClipSource::Pattern {
                pattern,
                offset: Tick::ZERO,
            },
            muted: false,
        },
        // Offset past the note: the window starts mid-bar, so only the
        // next pass's note plays, cut by the clip end.
        Clip {
            id: ClipId(901),
            track,
            start: Tick(4 * bar),
            length: Tick(bar / 2 + 48),
            source: ClipSource::Pattern {
                pattern,
                offset: Tick(bar / 2),
            },
            muted: false,
        },
        Clip {
            id: ClipId(902),
            track,
            start: Tick(8 * bar),
            length: Tick(bar),
            source: ClipSource::Pattern {
                pattern,
                offset: Tick::ZERO,
            },
            muted: true,
        },
    ];
    let song = midi_song(&project, MidiScope::Song).unwrap();
    let starts: Vec<_> = song.parts[0]
        .notes
        .iter()
        .map(|note| (note.start.0, note.length.0))
        .collect();
    assert_eq!(starts, vec![(0, 96), (bar, 96), (4 * bar + bar / 2, 48)]);
}

/// A looped channel exports the notes playback plays, in a pattern and
/// through clips with an offset.
#[test]
fn export_expands_channel_loops_as_playback_does() {
    let notes = vec![note(1, 0, 24, 60, 0.5), note(2, 96, 24, 62, 0.5)];
    let mut project = project_with(notes, vec![note(3, 96, 24, 40, 0.5)]);
    project.patterns[0].length = PatternLength::Steps(8);
    project.channels[0].loop_steps = Some(3);
    let pattern = project.patterns[0].id;
    let starts = |song: &MidiSong, part: usize| {
        song.parts[part]
            .notes
            .iter()
            .map(|note| note.start.0)
            .collect::<Vec<_>>()
    };
    let song = midi_song(&project, MidiScope::Pattern(pattern)).unwrap();
    let rendered = crate::compile_song(&project, &Default::default(), &Default::default());
    let played: Vec<_> = rendered.patterns[0]
        .notes
        .iter()
        .filter(|note| note.channel == 0)
        .map(|note| note.start.0)
        .collect();
    assert_eq!(starts(&song, 0), vec![0, 72, 144]);
    assert_eq!(starts(&song, 0), played);
    assert_eq!(
        starts(&song, 1),
        vec![96],
        "a channel with no loop is as written"
    );

    let track = project.playlist.tracks[0].id;
    project.playlist.clips = vec![Clip {
        id: ClipId(900),
        track,
        start: Tick(1000),
        length: Tick(192),
        source: ClipSource::Pattern {
            pattern,
            offset: Tick(100),
        },
        muted: false,
    }];
    let song = midi_song(&project, MidiScope::Song).unwrap();
    // 144 of the first pass, then 0 and 72 of the second, less the offset.
    assert_eq!(starts(&song, 0), vec![1044, 1092, 1164]);
}

const RATE: u32 = 48_000;
/// Frames in a tick at 120 BPM and `RATE`.
const FRAMES_PER_TICK: usize = 250;

/// The ticks at which the engine starts notes of channel `solo` in the first
/// `ticks` ticks of the song, heard as clicks of a one-frame sample.
fn engine_onsets(project: &Project, solo: usize, ticks: usize) -> Vec<u64> {
    let mut project = project.clone();
    for (index, channel) in project.channels.iter_mut().enumerate() {
        channel.muted = index != solo;
        channel.kind = ChannelKind::Sampler {
            sample: Some(SampleId(1)),
            root_key: 60,
        };
    }
    let mut pool = SamplePool::new();
    pool.insert(
        SampleId(1),
        Arc::new(SampleBuffer {
            sample_rate: RATE,
            channels: 1,
            frames: 1,
            data: Box::new([1.0]),
        }),
    );
    let song = crate::compile_song(&project, &pool, &Default::default());
    let (mut renderer, mut handle) = Renderer::new(RATE, MAX_BLOCK_FRAMES);
    for command in [
        EngineCommand::SwapSong(Box::new(song)),
        EngineCommand::SetPlayMode(PlayMode::Song),
        EngineCommand::Play,
    ] {
        handle.send(command).unwrap();
    }
    // Each block is one tick, stereo.
    let mut block = vec![0.0; FRAMES_PER_TICK * 2];
    (0..ticks as u64)
        .filter(|_| {
            renderer.render(&mut block);
            block.iter().any(|sample| *sample != 0.0)
        })
        .collect()
}

/// Exported notes start on the ticks the engine plays them at, with swing,
/// time shift, a loop, a clip offset and a clip that ends mid-pattern.
#[test]
fn exported_ticks_equal_the_positions_the_engine_plays() {
    let notes = |first: u64| {
        [0, 24, 72, 96, 168, 204]
            .into_iter()
            .zip(first..)
            .map(|(start, id)| note(id, start, 6, 60, 1.0))
            .collect::<Vec<_>>()
    };
    let mut project = project_with(notes(1), notes(11));
    project.tempo = Bpm(120.0);
    project.swing = 0.6;
    // The note at 204 lies past the pattern's end and never plays.
    project.patterns[0].length = PatternLength::Steps(8);
    project.channels[0].voice.time_shift = 0.7;
    project.channels[0].voice.swing_mix = 0.5;
    project.channels[1].loop_steps = Some(3);
    let pattern = project.patterns[0].id;
    let track = project.playlist.tracks[0].id;
    let clip = |id, start, length, offset| Clip {
        id: ClipId(id),
        track,
        start: Tick(start),
        length: Tick(length),
        source: ClipSource::Pattern {
            pattern,
            offset: Tick(offset),
        },
        muted: false,
    };
    project.playlist.clips = vec![clip(900, 0, 480, 0), clip(901, 600, 300, 30)];
    let song = midi_song(&project, MidiScope::Song).unwrap();
    for (index, part) in song.parts.iter().enumerate() {
        let exported: Vec<_> = part.notes.iter().map(|note| note.start.0).collect();
        assert!(exported.len() > 10, "{exported:?}");
        assert_eq!(exported, engine_onsets(&project, index, 1000));
    }
    let shifted = song.parts[0].notes[0].start;
    assert_eq!(shifted, Tick(17), "0.7 of a 24-tick step");
}

/// A layer is one part, timed as its first child plays it.
#[test]
fn a_layer_exports_with_its_first_childs_timing() {
    let mut project = project_with(vec![note(1, 0, 24, 60, 0.5)], Vec::new());
    let child = project.channels[1].id;
    project.channels[1].voice.time_shift = 0.5;
    project.channels[0].kind = ChannelKind::Layer {
        children: vec![child],
    };
    let song = midi_song(&project, MidiScope::Pattern(project.patterns[0].id)).unwrap();
    assert_eq!(song.parts[0].notes[0].start, Tick(12));
}

/// Bytes of a track chunk around `body`.
fn chunk(body: &[u8]) -> Vec<u8> {
    let mut out = b"MTrk".to_vec();
    out.extend((body.len() as u32).to_be_bytes());
    out.extend_from_slice(body);
    out
}

fn header(format: u16, tracks: u16, ppq: u16) -> Vec<u8> {
    let mut out = b"MThd".to_vec();
    out.extend(6u32.to_be_bytes());
    out.extend(format.to_be_bytes());
    out.extend(tracks.to_be_bytes());
    out.extend(ppq.to_be_bytes());
    out
}

#[test]
fn type_zero_splits_channels_and_reads_running_status() {
    // PPQ 480: a quarter note is 480 file ticks, 96 project ticks.
    let mut bytes = header(0, 1, 480);
    bytes.extend(chunk(&[
        0x00, 0xff, 0x03, 0x04, b'S', b'o', b'n', b'g', // track name
        0x00, 0xf0, 0x02, 0x7e, 0xf7, // sysex
        0x00, 0x90, 60, 100, // ch 1 on
        0x00, 64, 90, // running status: ch 1 on, key 64
        0x00, 0x99, 36, 127, // ch 10 on
        0x83, 0x60, 0x80, 60, 0, // 480 later: ch 1 off key 60
        0x00, 0x90, 64, 0, // velocity 0 note-off key 64
        0x81, 0x70, 0x89, 36, 0, // 240 later: ch 10 off
        0x00, 0xff, 0x2f, 0x00,
    ]));
    let song = song_from_file(&parse_midi(&bytes).unwrap());
    assert_eq!(song.parts.len(), 2);
    let melody = &song.parts[0];
    assert_eq!(melody.channel, 0);
    assert_eq!(melody.name, "Song 1");
    assert_eq!(
        melody
            .notes
            .iter()
            .map(|n| (n.start.0, n.length.0, n.key))
            .collect::<Vec<_>>(),
        vec![(0, 96, 60), (0, 96, 64)]
    );
    assert!(close(melody.notes[0].velocity, 100.0 / 127.0));
    let drums = &song.parts[1];
    assert_eq!(drums.channel, 9);
    assert_eq!((drums.notes[0].start.0, drums.notes[0].length.0), (0, 144));
    assert!(song.tempos.is_empty());
    assert_eq!(song.tempo().0, 120.0);
}

#[test]
fn type_one_gives_a_part_per_track_and_reads_the_tempo_map() {
    let mut bytes = header(1, 3, 960);
    bytes.extend(chunk(&[
        0x00, 0xff, 0x58, 0x04, 3, 2, 24, 8, // 3/4
        0x00, 0xff, 0x51, 0x03, 0x09, 0x27, 0xc0, // 600000 us = 100 BPM
        0x87, 0x40, 0xff, 0x51, 0x03, 0x07, 0xa1, 0x20, // 960 later: 500000 us = 120 BPM
        0x00, 0xff, 0x2f, 0x00,
    ]));
    bytes.extend(chunk(&[
        0x00, 0xff, 0x03, 0x04, b'B', b'a', b's', b's', //
        0x00, 0x92, 40, 64, //
        0x83, 0x60, 0x82, 40, 0, // 480: half a quarter = 48 ticks
        0x00, 0xff, 0x2f, 0x00,
    ]));
    bytes.extend(chunk(&[
        // Two overlapping notes of one key end first-in first-out.
        0x00, 0x90, 72, 10, //
        0x87, 0x40, 0x90, 72, 20, // at 960
        0x87, 0x40, 0x80, 72, 0, // at 1920: ends the first
        0x87, 0x40, 0x80, 72, 0, // at 2880: ends the second
        0x00, 0xff, 0x2f, 0x00,
    ]));
    let song = song_from_file(&parse_midi(&bytes).unwrap());
    assert_eq!(
        song.time_signature,
        Some(TimeSignature {
            numerator: 3,
            denominator: 4
        })
    );
    assert_eq!(song.tempos.len(), 2);
    assert_eq!(song.tempos[0].0, Tick(0));
    assert!((song.tempos[0].1.0 - 100.0).abs() < 1e-9);
    assert_eq!(song.tempos[1].0, Tick(96));
    assert!((song.tempos[1].1.0 - 120.0).abs() < 1e-9);
    assert_eq!(song.tempo().0, 100.0);
    assert_eq!(song.parts.len(), 2);
    assert_eq!(song.parts[0].name, "Bass");
    assert_eq!(song.parts[0].channel, 2);
    assert_eq!(song.parts[0].notes[0].length, Tick(48));
    let lead: Vec<_> = song.parts[1]
        .notes
        .iter()
        .map(|n| (n.start.0, n.length.0))
        .collect();
    assert_eq!(lead, vec![(0, 192), (96, 192)]);
    assert_eq!(song.parts[1].name, "MIDI 1");
}

#[test]
fn ppq_conversion_rounds_to_the_nearest_project_tick() {
    assert_eq!(to_project_ticks(480, 480), Tick(96));
    assert_eq!(to_project_ticks(1, 480), Tick(0));
    assert_eq!(to_project_ticks(3, 480), Tick(1));
    assert_eq!(to_project_ticks(96, 96), Tick(96));
    assert_eq!(to_project_ticks(48, 24), Tick(192));
    assert_eq!(to_project_ticks(7, 0), Tick(672), "PPQ 0 reads as 1");
}

#[test]
fn tempo_values_round_trip() {
    assert_eq!(micros_from_bpm(Bpm(120.0)), 500_000);
    assert!((bpm_from_micros(500_000).0 - 120.0).abs() < 1e-9);
    let micros = micros_from_bpm(Bpm(93.5));
    assert!((bpm_from_micros(micros).0 - 93.5).abs() < 0.001);
}

#[test]
fn bad_files_are_errors() {
    assert_eq!(parse_midi(b"RIFF"), Err(MidiError::NotMidi));
    assert_eq!(
        parse_midi(&header(2, 0, 96)),
        Err(MidiError::UnsupportedFormat(2))
    );
    assert_eq!(parse_midi(&header(1, 0, 0xe728)), Err(MidiError::Smpte));
    let mut truncated = header(0, 1, 96);
    truncated.extend(b"MTrk\x00\x00\x00\x09\x00\x90");
    assert_eq!(parse_midi(&truncated), Err(MidiError::Truncated));
    let mut no_status = header(0, 1, 96);
    no_status.extend(chunk(&[0x00, 60, 100]));
    assert_eq!(parse_midi(&no_status), Err(MidiError::NoStatus));
}

#[test]
fn files_round_trip_on_disk() {
    let project = project_with(vec![note(1, 0, 96, 60, 0.5)], Vec::new());
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.mid");
    let pattern = project.patterns[0].id;
    let written = save_midi(&project, MidiScope::Pattern(pattern), &path)
        .unwrap()
        .unwrap();
    assert_eq!(written.note_count(), 1);
    let read = load_midi(&path).unwrap();
    assert_eq!(read.note_count(), 1);
    let empty = Project::new_default();
    let blank = dir.path().join("blank.mid");
    save_midi(&empty, MidiScope::Song, &blank).unwrap();
    assert!(matches!(
        load_midi(&blank),
        Err(crate::ProjectError::Midi {
            source: MidiError::NoNotes,
            ..
        })
    ));
}

#[test]
fn midi_files_are_known_by_extension() {
    assert!(is_midi_file(std::path::Path::new("/a/song.mid")));
    assert!(is_midi_file(std::path::Path::new("/a/SONG.MIDI")));
    assert!(!is_midi_file(std::path::Path::new("/a/song.wav")));
    assert!(!is_midi_file(std::path::Path::new("/a/mid")));
}
