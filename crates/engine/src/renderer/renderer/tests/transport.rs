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
fn song_mode_loops_over_the_time_selection() {
    // Notes at 24 and 120; the selection 96..192 holds only the second.
    let mut looped = song(vec![note(24, 24, 0), note(120, 24, 0)]);
    looped.loop_region = studio_core::LoopRegion::between(Tick(96), Tick(192));
    let mut rig = Rig::new(looped);
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::Play);
    let pass = 96 * TICK;
    let out = rig.left(192 * TICK + pass * 2 + pass / 2);
    assert!(out[24 * TICK] > 0.1, "plays up to the selection first");
    // Each pass after the first lap starts at 96 and sounds the note at 120.
    for lap in 0..2 {
        let note = 192 * TICK + lap * pass + 24 * TICK;
        assert!(out[note] > 0.1, "lap {lap}");
    }
    let state = rig.state();
    assert!(state.playing, "a selection never ends the song");
    assert!(state.playhead >= Tick(96) && state.playhead < Tick(192));
}

#[test]
fn skip_markers_jump_and_pause_markers_stop_song_playback() {
    use studio_core::{RenderMarker, RenderMarkerAction};
    // Notes at 24 and 120; a skip at 48 jumps over the second to 144, and
    // a pause at 168 stops there.
    let mut marked = song(vec![note(24, 24, 0), note(120, 24, 0)]);
    marked.markers = vec![
        RenderMarker {
            at: Tick(48),
            action: RenderMarkerAction::Skip { to: Tick(144) },
        },
        RenderMarker {
            at: Tick(168),
            action: RenderMarkerAction::Pause,
        },
    ];
    let mut rig = Rig::new(marked);
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::Play);
    let out = rig.left(192 * TICK);
    assert!(out[24 * TICK] > 0.1, "plays up to the skip");
    // Unskipped, the note at 120 would sound here; skipped, this is after
    // the pause.
    let quiet = out[121 * TICK..140 * TICK].iter().all(|s| s.abs() < 0.1);
    assert!(quiet, "the note at 120 is skipped");
    let state = rig.state();
    assert!(!state.playing, "the pause marker stops playback");
    assert_eq!(state.playhead, Tick(168));
    // Playing again starts from the pause marker without stopping at once.
    rig.send(EngineCommand::Play);
    rig.left(8 * TICK);
    assert!(rig.state().playing);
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
            audio: Default::default(),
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
    assert!(before[declick_frames(RATE) as usize] > 0.1);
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
    rig.send(EngineCommand::StartRecording {
        count_in_bars: 1,
        loop_song: false,
    });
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
    rig.send(EngineCommand::StartRecording {
        count_in_bars: 0,
        loop_song: false,
    });
    rig.left((BAR as usize + 6) * TICK);
    let state = rig.state();
    assert_eq!(state.playhead, Tick(6));
    assert_eq!(state.recording.unwrap().elapsed, Tick(BAR + 6));
    rig.send(EngineCommand::Stop);
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::SetPosition(Tick(BAR)));
    rig.send(EngineCommand::StartRecording {
        count_in_bars: 0,
        loop_song: false,
    });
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
    rig.send(EngineCommand::StartRecording {
        count_in_bars: 1,
        loop_song: false,
    });
    // Three quarter-note clicks, then the transport starts on the next frame.
    rig.left(3 * 96 * TICK);
    assert!(!rig.state().playing);
    rig.left(1);
    assert!(rig.state().playing);
}

#[test]
fn count_in_can_last_several_bars_with_an_accent_on_each() {
    let mut rig = Rig::new(song(vec![note(0, 24, 0)]));
    rig.send(EngineCommand::StartRecording {
        count_in_bars: 2,
        loop_song: false,
    });
    let beat = 96 * TICK;
    let out = rig.left(BAR as usize * 2 * TICK);
    assert!(!rig.state().playing, "two bars of clicks come first");
    let accent = &out[..64];
    assert_eq!(accent, &out[BAR as usize * TICK..BAR as usize * TICK + 64]);
    assert_ne!(accent, &out[beat..beat + 64]);
    rig.left(1);
    assert!(rig.state().playing);
}

#[test]
fn song_recording_loops_over_the_selection_only_when_asked() {
    for loop_song in [false, true] {
        let mut looped = song(vec![]);
        looped.loop_region = studio_core::LoopRegion::between(Tick(96), Tick(192));
        looped.song_length = Tick(BAR * 4);
        let mut rig = Rig::new(looped);
        rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
        rig.send(EngineCommand::SetPosition(Tick(96)));
        rig.send(EngineCommand::StartRecording {
            count_in_bars: 0,
            loop_song,
        });
        rig.left(96 * 2 * TICK + 10 * TICK);
        let state = rig.state();
        let recording = state.recording.unwrap();
        // The clock counts every pass, looped or not.
        assert_eq!(
            recording.elapsed,
            Tick(96 * 2 + 10),
            "loop_song {loop_song}"
        );
        let playhead = if loop_song { 106 } else { 96 * 3 + 10 };
        assert_eq!(state.playhead, Tick(playhead), "loop_song {loop_song}");
    }
}

#[test]
fn pausing_a_looping_recording_is_silent_and_stays_paused() {
    // Notes fill the loop, so any sound after the pause is a bug.
    let mut looped = song((0..8).map(|step| note(96 + step * 12, 12, 0)).collect());
    looped.loop_region = studio_core::LoopRegion::between(Tick(96), Tick(192));
    let mut rig = Rig::new(looped);
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::SetPosition(Tick(96)));
    rig.send(EngineCommand::StartRecording {
        count_in_bars: 0,
        loop_song: true,
    });
    rig.left(150 * TICK);
    rig.send(EngineCommand::EndRecording);
    rig.send(EngineCommand::Pause);
    // Let the declick of the cut notes finish first.
    rig.left(declick_frames(RATE) as usize + 1);
    assert_eq!(first_sound(&rig.left(RATE as usize)), None);
    let state = rig.state();
    assert!(!state.playing);
    assert!(state.recording.is_none());
}

fn faded_song(audio: studio_core::RenderClipAudio) -> studio_core::RenderSong {
    let mut song = audio_song();
    if let RenderClipKind::Audio { audio: target, .. } = &mut song.clips[0].kind {
        *target = audio;
    }
    song
}

#[test]
fn audio_clip_fades_shape_the_level() {
    let fades = studio_core::ClipFades {
        fade_in: Tick(48),
        fade_out: Tick(24),
        fade_in_curve: studio_core::FadeCurve::Linear,
        fade_out_curve: studio_core::FadeCurve::Linear,
    };
    let mut plain = Rig::new(audio_song());
    let mut faded = Rig::new(faded_song(studio_core::RenderClipAudio {
        fades,
        ..Default::default()
    }));
    for rig in [&mut plain, &mut faded] {
        rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
        rig.send(EngineCommand::Play);
    }
    let full = plain.left(60_000);
    let out = faded.left(60_000);
    let at = |tick: usize| out[tick * TICK] / full[tick * TICK];
    assert!(at(97) < 0.05, "starts near silence: {}", at(97));
    assert!((at(96 + 24) - 0.5).abs() < 0.02, "half way in: {}", at(120));
    assert!((at(150) - 1.0).abs() < 1e-3, "full between the fades");
    assert!(
        (at(192 - 12) - 0.5).abs() < 0.02,
        "half way out: {}",
        at(180)
    );
}

#[test]
fn audio_clip_gain_scales_the_level() {
    let mut plain = Rig::new(audio_song());
    // -6.02 dB is half the amplitude.
    let mut quiet = Rig::new(faded_song(studio_core::RenderClipAudio {
        gain_millibels: -602,
        ..Default::default()
    }));
    for rig in [&mut plain, &mut quiet] {
        rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
        rig.send(EngineCommand::Play);
    }
    let full = plain.left(60_000);
    let out = quiet.left(60_000);
    let ratio = out[150 * TICK] / full[150 * TICK];
    assert!((ratio - 0.5).abs() < 0.01, "gain {ratio}");
}

#[test]
fn a_prepared_buffer_plays_from_the_stretched_offset_at_the_pitched_speed() {
    let mut song = faded_song(studio_core::RenderClipAudio {
        buffer: Some(0),
        buffer_ppm: 2_000_000,
        speed_ppm: 2_000_000,
        ..Default::default()
    });
    // A ramp: each frame's value is its index, so the output shows the
    // position read and how fast it moves.
    let frames = RATE as usize * 4;
    song.clip_buffers = vec![std::sync::Arc::new(studio_core::SampleBuffer {
        sample_rate: RATE,
        channels: 1,
        frames,
        data: (0..frames).map(|frame| frame as f32).collect(),
    })];
    let mut rig = Rig::new(song);
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::Play);
    let out = rig.left(60_000);
    let start = 96 * TICK;
    // Frames advance two at a time for an octave up, so one step is twice
    // the channel gain.
    // Measured past the declick at the clip start.
    let steady = start + declick_frames(RATE) as usize;
    let gain = (out[steady + 1] - out[steady]) / 2.0;
    let speed = (out[steady + 1001] - out[steady + 1]) / 1000.0 / gain;
    assert!((speed - 2.0).abs() < 0.01, "speed {speed}");
    // Offset 10 sample frames lands on prepared frame 20.
    let first = out[steady] / gain - 2.0 * (steady - start) as f32;
    assert!((first - 20.0).abs() < 0.5, "first frame {first}");
}

/// Plays `song` from the start and returns the left output of the first
/// `frames` frames.
fn rendered(song: studio_core::RenderSong, frames: usize) -> Vec<f32> {
    let mut rig = Rig::new(song);
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::Play);
    rig.left(frames)
}

fn largest_jump(out: &[f32]) -> f32 {
    out.windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

#[test]
fn clip_edges_in_the_middle_of_a_sample_do_not_click() {
    let out = rendered(audio_song(), 60_000);
    let level = out[144 * TICK];
    assert!(level > 0.1);
    // A steady signal cut on both sides moves by one declick step at most.
    let step = level / declick_frames(RATE) as f32;
    let jump = largest_jump(&out);
    assert!(jump <= step * 1.01, "jump {jump}, step {step}");
}

#[test]
fn a_clip_that_outlasts_its_sample_ends_without_a_click() {
    let mut song = audio_song();
    song.channels[0].sample = Some(dc(1_000));
    let out = rendered(song, 60_000);
    let level = out[96 * TICK + 500];
    assert!(level > 0.1);
    let jump = largest_jump(&out);
    assert!(jump <= level / declick_frames(RATE) as f32 * 1.01, "{jump}");
}

#[test]
fn a_clip_from_the_sample_start_keeps_its_attack() {
    let mut song = audio_song();
    if let RenderClipKind::Audio { offset_frames, .. } = &mut song.clips[0].kind {
        *offset_frames = 0;
    }
    let out = rendered(song, 60_000);
    assert_eq!(out[96 * TICK], out[144 * TICK]);
}

#[test]
fn a_sliced_clip_plays_like_the_whole_one() {
    let whole = audio_song();
    let mut sliced = audio_song();
    let mut right = sliced.clips[0];
    sliced.clips[0].end = Tick(144);
    right.start = Tick(144);
    if let RenderClipKind::Audio { offset_frames, .. } = &mut right.kind {
        *offset_frames += 48 * TICK as u64;
    }
    sliced.clips.insert(1, right);
    let whole = rendered(whole, 60_000);
    let sliced = rendered(sliced, 60_000);
    let worst = whole
        .iter()
        .zip(&sliced)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f32::max);
    assert!(worst < 1e-5, "off by {worst}");
}

#[test]
fn clip_fades_are_silent_at_both_ends_and_gain_scales_the_level() {
    let plain = rendered(audio_song(), 60_000);
    let out = rendered(
        faded_song(studio_core::RenderClipAudio {
            fades: studio_core::ClipFades {
                fade_in: Tick(24),
                fade_out: Tick(24),
                ..Default::default()
            },
            gain_millibels: -600,
            ..Default::default()
        }),
        60_000,
    );
    assert_eq!(out[96 * TICK], 0.0);
    assert_eq!(out[192 * TICK], 0.0);
    let ratio = out[144 * TICK] / plain[144 * TICK];
    assert!((ratio - 0.501_187).abs() < 1e-4, "gain {ratio}");
}
