use std::sync::Arc;

use studio_core::{
    ChannelId, Clip, ClipId, Note, NoteId, Pattern, PatternId, PatternLane, PatternLength,
    SampleBuffer, SampleId,
};

use super::*;

fn note(id: u64, tick: u64, muted: bool) -> Note {
    Note {
        id: NoteId(id),
        start: Tick(tick),
        length: Tick(24),
        key: 60,
        velocity: 0.8,
        pan: -0.3,
        muted,
    }
}

#[test]
fn maps_sample_channel_and_pattern_ids_and_filters_muted_events() {
    let mut project = Project::new_default();
    let first = ChannelId(40);
    let second = ChannelId(30);
    project.channels[0].id = first;
    project.channels[0].mixer_track = MixerTrackIndex(4);
    project.channels[0].kind = ChannelKind::Sampler {
        sample: Some(SampleId(5)),
        root_key: 63,
    };
    project.channels[1].id = second;
    project.channels[1].kind = ChannelKind::AudioClip {
        sample: SampleId(6),
    };

    let pattern = PatternId(60);
    project.patterns.push(Pattern::numbered(pattern, 2));
    project.patterns[0].length = PatternLength::Steps(13);
    project.patterns[1].lanes = vec![
        PatternLane {
            channel: second,
            notes: vec![note(1, 200, false), note(2, 780, true)],
        },
        PatternLane {
            channel: first,
            notes: vec![note(3, 20, false)],
        },
    ];

    let track = project.playlist.tracks[0].id;
    let muted_track = project.playlist.tracks[1].id;
    project.playlist.tracks[1].muted = true;
    let from_pattern = ClipSource::Pattern {
        pattern,
        offset: Tick(9),
    };
    let from_audio = ClipSource::Audio {
        channel: second,
        offset_frames: 8,
    };
    project.playlist.clips = vec![
        Clip {
            id: ClipId(1),
            track,
            start: Tick(300),
            length: Tick(30),
            source: from_audio,
            muted: false,
        },
        Clip {
            id: ClipId(2),
            track,
            start: Tick(10),
            length: Tick(500),
            source: from_pattern,
            muted: false,
        },
        Clip {
            id: ClipId(3),
            track,
            start: Tick(1000),
            length: Tick(30),
            source: from_audio,
            muted: true,
        },
        Clip {
            id: ClipId(4),
            track: muted_track,
            start: Tick(2000),
            length: Tick(30),
            source: from_audio,
            muted: false,
        },
    ];
    let buffer = Arc::new(SampleBuffer {
        sample_rate: 48000,
        channels: 1,
        frames: 1,
        data: Box::new([0.5]),
    });
    let mut pool = SamplePool::new();
    pool.insert(SampleId(5), buffer.clone());

    let song = compile_song(&project, &pool);
    assert_eq!(song.channels[0].sample.as_ref(), Some(&buffer));
    assert_eq!(song.channels[0].root_key, 63);
    assert_eq!(song.channels[0].mixer_track, 4);
    assert!(song.channels[1].sample.is_none());
    assert_eq!(song.patterns[0].length, Tick(312));
    assert_eq!(song.patterns[1].length, Tick(1152));
    let notes: Vec<_> = song.patterns[1]
        .notes
        .iter()
        .map(|note| (note.start, note.channel))
        .collect();
    assert_eq!(notes, vec![(Tick(20), 0), (Tick(200), 1)]);
    assert_eq!(song.clips.len(), 2);
    assert_eq!(
        song.clips[0].kind,
        RenderClipKind::Pattern {
            pattern: 1,
            offset: Tick(9)
        }
    );
    assert_eq!(
        song.clips[1].kind,
        RenderClipKind::Audio {
            channel: 1,
            offset_frames: 8
        }
    );
    assert_eq!(song.song_length, Tick(510));
}

#[test]
fn preserves_track_number_and_repairs_bad_routes() {
    let mut project = Project::new_default();
    for (index, track) in project.mixer.tracks.iter_mut().enumerate() {
        track.pan = index as f32 / 100.0;
    }
    project.mixer.tracks[1].route_to = MixerTrackIndex(4);
    project.mixer.tracks[3].route_to = MixerTrackIndex(2);
    project.mixer.tracks[2].route_to = MixerTrackIndex(3);
    project.mixer.tracks[5].route_to = MixerTrackIndex(5);
    project.mixer.tracks[6].route_to = MixerTrackIndex(u16::MAX);
    let song = compile_song(&project, &SamplePool::new());
    for (model, render) in project.mixer.tracks.iter().zip(&song.mixer) {
        assert_eq!(model.pan, render.pan);
    }
    let routes: Vec<_> = song
        .mixer
        .iter()
        .take(7)
        .map(|track| track.route_to)
        .collect();
    assert_eq!(routes, vec![0, 4, 3, 0, 0, 0, 0]);
}
