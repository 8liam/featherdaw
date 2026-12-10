use studio_core::{Bpm, EngineCommand, PlayMode, RenderClip, RenderClipKind, Tick};

use super::fixture::{BAR, RATE, Rig, TICK, dc, first_sound, note, song};
use crate::voice::pool::declick_frames;

#[test]
fn silent_when_stopped() {
    let mut rig = Rig::new(song(vec![note(0, 24, 0)]));
    assert_eq!(first_sound(&rig.left(RATE as usize)), None);
    assert!(!rig.state().playing);
}

#[test]
fn a_note_starts_on_its_frame() {
    let mut rig = Rig::playing(song(vec![note(24, 24, 0)]));
    let out = rig.left(20_000);
    assert_eq!(first_sound(&out), Some(24 * TICK));
    // Note-off at the note end, then the declick.
    let end = 48 * TICK;
    assert!(out[end - 1] > 0.1);
    assert_eq!(out[end + declick_frames(RATE) as usize], 0.0);
}

#[test]
fn a_command_applies_in_the_next_callback() {
    let mut rig = Rig::new(song(vec![note(0, 24, 0)]));
    rig.left(64);
    rig.send(EngineCommand::Play);
    assert_eq!(first_sound(&rig.left(64)), Some(0));
    assert!(rig.state().playing);
}

#[test]
fn pattern_mode_loops() {
    let mut rig = Rig::playing(song(vec![note(24, 24, 0)]));
    let bar = BAR as usize * TICK;
    let out = rig.left(bar * 3);
    for pass in 0..3 {
        let start = pass * bar + 24 * TICK;
        assert_eq!(out[start - 1], 0.0);
        assert!(out[start] > 0.1, "pass {pass}");
    }
    assert!(rig.state().playing);
}

#[test]
fn the_playhead_never_reads_the_loop_length() {
    let mut rig = Rig::playing(song(Vec::new()));
    rig.left(BAR as usize * TICK);
    assert_eq!(rig.state().playhead, Tick::ZERO);
}

#[test]
fn an_uneven_tempo_does_not_drift() {
    let mut uneven = song(vec![note(0, 24, 0)]);
    uneven.tempo = Bpm(130.0);
    let mut rig = Rig::playing(uneven);
    let loop_frames = BAR as f64 * f64::from(RATE) * 60.0 / (130.0 * 96.0);
    let out = rig.left((loop_frames * 20.0) as usize + 100);
    let start = (loop_frames * 20.0).ceil() as usize;
    assert_eq!(out[start - 1], 0.0);
    assert!(out[start] > 0.1);
}

#[test]
fn block_size_does_not_change_the_audio() {
    let notes = vec![note(0, 12, 0), note(25, 3, 0), note(190, 300, 0)];
    let mut whole = Rig::playing(song(notes.clone()));
    let mut pieces = Rig::playing(song(notes));
    let expected = whole.stereo(200_000);
    let mut actual = Vec::new();
    for length in [1, 7, 64, 512, 999].iter().cycle() {
        let length = (*length).min((expected.len() - actual.len()) / 2);
        actual.extend(pieces.stereo(length));
        if actual.len() == expected.len() {
            break;
        }
    }
    assert_eq!(actual, expected);
}

#[test]
fn song_mode_stops_at_the_end() {
    let mut rig = Rig::new(song(vec![note(0, 24, 0), note(360, 48, 0)]));
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::Play);
    let end = BAR as usize * TICK;
    let out = rig.left(end + RATE as usize);
    assert!(out[end - 1] > 0.1);
    // The last note is cut at the clip end and fades out.
    assert_eq!(
        first_sound(&out[end + declick_frames(RATE) as usize..]),
        None
    );
    let state = rig.state();
    assert!(!state.playing);
    assert_eq!(state.playhead, Tick::ZERO);
}

#[test]
fn a_pattern_repeats_inside_a_longer_clip() {
    let mut long = song(vec![note(24, 24, 0)]);
    long.clips[0].end = Tick(BAR * 2 + 48);
    long.song_length = Tick(BAR * 3);
    let mut rig = Rig::new(long);
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::Play);
    let out = rig.left(BAR as usize * 3 * TICK);
    for pass in 0..3 {
        let start = (pass * BAR as usize + 24) * TICK;
        assert_eq!(out[start - 1], 0.0, "pass {pass}");
        assert!(out[start] > 0.1, "pass {pass}");
    }
}

#[test]
fn a_clip_offset_skips_into_the_pattern() {
    let mut trimmed = song(vec![note(0, 12, 0), note(48, 12, 0)]);
    trimmed.clips[0] = RenderClip {
        start: Tick(96),
        end: Tick(192),
        kind: RenderClipKind::Pattern {
            pattern: 0,
            offset: Tick(24),
        },
    };
    trimmed.song_length = Tick(192);
    let mut rig = Rig::new(trimmed);
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::Play);
    assert_eq!(first_sound(&rig.left(60_000)), Some((96 + 24) * TICK));
}

fn audio_song() -> studio_core::RenderSong {
    let mut audio = song(Vec::new());
    audio.channels[0].sample = Some(dc(RATE as usize * 4));
    audio.clips[0] = RenderClip {
        start: Tick(96),
        end: Tick(192),
        kind: RenderClipKind::Audio {
            channel: 0,
            offset_frames: 10,
        },
    };
    audio.song_length = Tick(BAR);
    audio
}

#[test]
fn an_audio_clip_plays_for_its_length() {
    let mut rig = Rig::new(audio_song());
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::Play);
    let out = rig.left(60_000);
    assert_eq!(first_sound(&out), Some(96 * TICK));
    assert!(out[192 * TICK - 1] > 0.1);
    assert_eq!(out[192 * TICK + declick_frames(RATE) as usize], 0.0);
}

#[test]
fn seeking_into_an_audio_clip_plays_it_once() {
    let mut rig = Rig::new(audio_song());
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::SetPosition(Tick(144)));
    rig.send(EngineCommand::Play);
    let before = rig.left(256);
    assert!(before[0] > 0.1);
    // A swap with the clip unchanged must not start a second voice.
    rig.send(EngineCommand::SwapSong(Box::new(audio_song())));
    let after = rig.left(256);
    assert_eq!(after[200], before[200]);
}

#[test]
fn deleting_an_audio_clip_silences_it() {
    let mut rig = Rig::new(audio_song());
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::SetPosition(Tick(100)));
    rig.send(EngineCommand::Play);
    rig.left(256);
    let mut empty = audio_song();
    empty.clips.clear();
    rig.send(EngineCommand::SwapSong(Box::new(empty)));
    assert_eq!(first_sound(&rig.left(1_000)[200..]), None);
}

#[test]
fn stop_rewinds_and_pause_keeps_the_position() {
    let mut rig = Rig::playing(song(Vec::new()));
    rig.left(100 * TICK);
    rig.send(EngineCommand::Pause);
    rig.left(1_000);
    assert_eq!(rig.state().playhead, Tick(100));
    rig.send(EngineCommand::Stop);
    rig.left(64);
    assert_eq!(rig.state().playhead, Tick::ZERO);
}

#[test]
fn swapping_the_song_keeps_the_playhead() {
    let mut rig = Rig::playing(song(Vec::new()));
    rig.left(100 * TICK);
    rig.send(EngineCommand::SwapSong(Box::new(song(vec![
        note(0, 6, 0),
        note(120, 6, 0),
    ]))));
    let out = rig.left(21 * TICK);
    assert_eq!(rig.state().playhead, Tick(121));
    // Only the note ahead of the playhead plays.
    assert_eq!(first_sound(&out), Some(20 * TICK));
}

#[test]
fn the_metronome_accents_the_bar() {
    let mut rig = Rig::new(song(Vec::new()));
    rig.send(EngineCommand::SetMetronome(true));
    rig.send(EngineCommand::Play);
    let beat = 96 * TICK;
    let out = rig.left(beat * 5);
    for index in 0..5 {
        assert!(out[index * beat].abs() > 0.4, "beat {index}");
        if index > 0 {
            assert_eq!(out[index * beat - 1], 0.0);
        }
    }
    assert_eq!(out[..64], out[beat * 4..beat * 4 + 64]);
    assert_ne!(out[..64], out[beat..beat + 64]);
}

#[test]
fn an_empty_song_does_not_hang() {
    let (mut renderer, mut handle) = crate::renderer::Renderer::new(RATE, 512);
    use studio_core::EngineControl;
    handle.send(EngineCommand::Play).unwrap();
    let mut out = [0.0; 1024];
    renderer.render(&mut out);
    assert!(handle.latest_state().playing);
    handle
        .send(EngineCommand::SetPlayMode(PlayMode::Song))
        .unwrap();
    renderer.render(&mut out);
    assert!(!handle.latest_state().playing);
}

#[test]
fn count_in_plays_clicks_before_notes_or_the_recording_clock() {
    let mut rig = Rig::new(song(vec![note(0, 24, 0)]));
    rig.send(EngineCommand::StartRecording { count_in: true });
    assert_eq!(first_sound(&rig.left(1)), Some(0));
    let state = rig.state();
    assert_eq!(state.playhead, Tick::ZERO);
    assert!(!state.playing);
    assert_eq!(state.recording.unwrap().started_at, None);

    rig.left(BAR as usize * TICK - 1);
    assert!(!rig.state().playing);
    assert_eq!(first_sound(&rig.left(1)), Some(0));
    let state = rig.state();
    assert!(state.playing);
    assert!(state.recording.unwrap().started_at.is_some());
}

#[test]
fn recording_clock_counts_loop_wraps_and_song_recording_keeps_running() {
    let mut rig = Rig::new(song(vec![]));
    rig.send(EngineCommand::StartRecording { count_in: false });
    rig.left((BAR as usize + 6) * TICK);
    let state = rig.state();
    assert_eq!(state.playhead, Tick(6));
    assert_eq!(state.recording.unwrap().elapsed, Tick(BAR + 6));
    rig.send(EngineCommand::Stop);
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::SetPosition(Tick(BAR)));
    rig.send(EngineCommand::StartRecording { count_in: false });
    rig.left(5 * TICK);
    let state = rig.state();
    assert!(state.playing);
    assert_eq!(state.recording.unwrap().origin, Tick(BAR));
    assert_eq!(state.playhead, Tick(BAR + 5));
    rig.send(EngineCommand::EndRecording);
    rig.left(1);
    assert!(!rig.state().playing);
}

#[test]
fn the_metronome_follows_the_beat_unit_and_accents_each_bar() {
    let mut six_eight = song(Vec::new());
    six_eight.time_signature = studio_core::TimeSignature {
        numerator: 6,
        denominator: 8,
    };
    let mut rig = Rig::new(six_eight);
    rig.send(EngineCommand::SetMetronome(true));
    rig.send(EngineCommand::Play);
    // Eighth-note clicks, accented every six.
    let beat = 48 * TICK;
    let out = rig.left(beat * 7);
    for index in 0..7 {
        assert!(out[index * beat].abs() > 0.4, "beat {index}");
    }
    let accent = &out[..64];
    assert_ne!(accent, &out[beat..beat + 64]);
    assert_ne!(accent, &out[beat * 5..beat * 5 + 64]);
    assert_eq!(accent, &out[beat * 6..beat * 6 + 64]);
}

#[test]
fn count_in_lasts_one_bar_of_the_signature() {
    let mut three_four = song(vec![note(0, 24, 0)]);
    three_four.time_signature = studio_core::TimeSignature {
        numerator: 3,
        denominator: 4,
    };
    let mut rig = Rig::new(three_four);
    rig.send(EngineCommand::StartRecording { count_in: true });
    // Three quarter-note clicks, then the transport starts on the next frame.
    rig.left(3 * 96 * TICK);
    assert!(!rig.state().playing);
    rig.left(1);
    assert!(rig.state().playing);
}
