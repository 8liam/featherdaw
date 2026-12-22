//! Performance mode: launches land on the grid, loop and stop.

use studio_core::audio::{LaunchTarget, RenderLaunchContent, RenderLaunchSlot, RenderPerformance};
use studio_core::{
    EngineCommand, EngineState, LaunchMode, LaunchQuantize, PlayMode, PlaylistTrackId,
    RenderClipAudio, RenderClipKind, RenderSong, Tick,
};

use super::fixture::*;

const TRACK: PlaylistTrackId = PlaylistTrackId(1);
const OTHER: PlaylistTrackId = PlaylistTrackId(2);
const BAR_FRAMES: usize = BAR as usize * TICK;
const SHORT: usize = 24 * TICK;
/// Voices fade out over this many frames once released.
const FADE: usize = 200;

fn slot(track: PlaylistTrackId, scene: u8, mode: LaunchMode) -> RenderLaunchSlot {
    RenderLaunchSlot {
        track,
        scene,
        mode,
        muted: false,
        content: RenderLaunchContent::Clip {
            kind: RenderClipKind::Pattern {
                pattern: 0,
                offset: Tick::ZERO,
            },
            length: Tick(BAR),
        },
    }
}

/// One short note at the start of a one-bar pattern.
fn grid(slots: Vec<RenderLaunchSlot>) -> RenderSong {
    let mut song = song(vec![note(0, 24, 0)]);
    song.performance = RenderPerformance {
        enabled: true,
        quantize: LaunchQuantize::Bar,
        slots,
    };
    song
}

fn press(track: PlaylistTrackId, scene: u8) -> EngineCommand {
    EngineCommand::Launch {
        target: LaunchTarget::Slot { track, scene },
        quantize: None,
    }
}

fn let_go(track: PlaylistTrackId, scene: u8) -> EngineCommand {
    EngineCommand::ReleaseLaunch {
        target: LaunchTarget::Slot { track, scene },
    }
}

fn playing_scene(state: &EngineState, track: PlaylistTrackId) -> Option<u8> {
    state.launch.lane(track)?.playing.map(|p| p.scene)
}

#[test]
fn a_quantized_launch_starts_exactly_on_the_next_bar() {
    let mut rig = Rig::playing(grid(vec![slot(TRACK, 0, LaunchMode::Trigger)]));
    // The arrangement holds the same pattern and stays silent.
    let before = 30_123;
    assert_eq!(first_sound(&rig.left(before)), None);
    rig.send(press(TRACK, 0));
    let out = rig.left(BAR_FRAMES * 2);
    assert_eq!(first_sound(&out), Some(BAR_FRAMES - before));
    let second = BAR_FRAMES * 2 - before;
    assert_eq!(first_sound(&out[second - 1_000..]), Some(1_000));
}

#[test]
fn each_quantize_setting_waits_for_its_own_grid() {
    let beat = 96 * TICK;
    for (quantize, at) in [
        (LaunchQuantize::Beat, beat),
        (LaunchQuantize::Bar, BAR_FRAMES),
        (LaunchQuantize::TwoBars, BAR_FRAMES * 2),
        (LaunchQuantize::FourBars, BAR_FRAMES * 4),
    ] {
        let mut rig = Rig::playing(grid(vec![slot(TRACK, 0, LaunchMode::Trigger)]));
        rig.left(TICK);
        rig.send(EngineCommand::Launch {
            target: LaunchTarget::Slot {
                track: TRACK,
                scene: 0,
            },
            quantize: Some(quantize),
        });
        let out = rig.left(at + TICK);
        assert_eq!(first_sound(&out), Some(at - TICK), "{quantize:?}");
    }
}

#[test]
fn an_unquantized_launch_starts_within_a_tick() {
    let mut rig = Rig::playing(grid(vec![slot(TRACK, 0, LaunchMode::Trigger)]));
    rig.left(10_010);
    rig.send(EngineCommand::Launch {
        target: LaunchTarget::Slot {
            track: TRACK,
            scene: 0,
        },
        quantize: Some(LaunchQuantize::Off),
    });
    assert!(first_sound(&rig.left(TICK * 2)).unwrap() < TICK);
}

#[test]
fn launching_starts_a_stopped_transport() {
    let mut rig = Rig::new(grid(vec![slot(TRACK, 0, LaunchMode::Trigger)]));
    rig.send(press(TRACK, 0));
    assert_eq!(first_sound(&rig.left(TICK)), Some(0));
    assert!(rig.state().playing);
}

#[test]
fn launches_are_ignored_outside_performance_mode() {
    let mut song = grid(vec![slot(TRACK, 0, LaunchMode::Trigger)]);
    song.performance.enabled = false;
    let mut rig = Rig::new(song);
    rig.send(press(TRACK, 0));
    assert_eq!(first_sound(&rig.left(TICK)), None);
    assert!(!rig.state().playing);
}

#[test]
fn a_gate_slot_stops_on_release() {
    let mut song = grid(vec![slot(TRACK, 0, LaunchMode::Gate)]);
    song.patterns[0].notes = vec![note(0, BAR, 0)];
    let mut rig = Rig::new(song);
    rig.send(press(TRACK, 0));
    assert!(rig.left(SHORT)[SHORT - 1] > 0.1);
    rig.send(let_go(TRACK, 0));
    let out = rig.left(BAR_FRAMES * 2);
    assert_eq!(first_sound(&out[FADE..]), None);
    let state = rig.state();
    assert!(state.launch.lane(TRACK).is_none());
    let span = state.launch.ended_since(0).next().unwrap();
    assert_eq!((span.start, span.end), (Tick(0), Tick(24)));
}

#[test]
fn a_gate_slot_let_go_before_its_bar_never_plays() {
    let mut rig = Rig::playing(grid(vec![slot(TRACK, 0, LaunchMode::Gate)]));
    rig.left(TICK);
    rig.send(press(TRACK, 0));
    rig.left(TICK);
    rig.send(let_go(TRACK, 0));
    assert_eq!(first_sound(&rig.left(BAR_FRAMES * 2)), None);
}

#[test]
fn trigger_slots_ignore_the_release() {
    let mut rig = Rig::new(grid(vec![slot(TRACK, 0, LaunchMode::Trigger)]));
    rig.send(press(TRACK, 0));
    rig.left(TICK);
    rig.send(let_go(TRACK, 0));
    rig.left(TICK);
    assert_eq!(playing_scene(&rig.state(), TRACK), Some(0));
}

#[test]
fn a_toggle_slot_stops_at_the_bar_after_its_second_press() {
    let mut rig = Rig::new(grid(vec![slot(TRACK, 0, LaunchMode::Toggle)]));
    rig.send(press(TRACK, 0));
    rig.left(SHORT * 2);
    rig.send(press(TRACK, 0));
    rig.left(TICK);
    let lane = *rig.state().launch.lane(TRACK).unwrap();
    assert_eq!(
        lane.queued.map(|q| (q.scene, q.at)),
        Some((None, Tick(BAR)))
    );
    assert_eq!(first_sound(&rig.left(BAR_FRAMES * 2)), None);
    assert!(rig.state().launch.lane(TRACK).is_none());
}

#[test]
fn a_new_launch_replaces_the_old_one_on_its_track_only() {
    let mut rig = Rig::new(grid(vec![
        slot(TRACK, 0, LaunchMode::Trigger),
        slot(TRACK, 1, LaunchMode::Trigger),
        slot(OTHER, 0, LaunchMode::Trigger),
    ]));
    rig.send(EngineCommand::Launch {
        target: LaunchTarget::Scene(0),
        quantize: None,
    });
    rig.left(TICK);
    rig.send(press(TRACK, 1));
    rig.left(TICK);
    let state = rig.state();
    assert_eq!(playing_scene(&state, TRACK), Some(0));
    assert_eq!(playing_scene(&state, OTHER), Some(0));
    rig.left(BAR_FRAMES);
    let state = rig.state();
    assert_eq!(playing_scene(&state, TRACK), Some(1));
    assert_eq!(playing_scene(&state, OTHER), Some(0));
}

#[test]
fn stop_slots_and_stop_commands_end_tracks_on_the_grid() {
    let stop = RenderLaunchSlot {
        content: RenderLaunchContent::Stop,
        ..slot(TRACK, 1, LaunchMode::Trigger)
    };
    for command in [
        press(TRACK, 1),
        EngineCommand::StopLaunches {
            track: None,
            quantize: None,
        },
    ] {
        let mut rig = Rig::new(grid(vec![slot(TRACK, 0, LaunchMode::Trigger), stop]));
        rig.send(press(TRACK, 0));
        rig.left(SHORT * 2);
        rig.send(command);
        rig.left(TICK);
        assert_eq!(playing_scene(&rig.state(), TRACK), Some(0));
        assert_eq!(first_sound(&rig.left(BAR_FRAMES * 2)), None);
        assert!(rig.state().playing, "the transport runs on");
    }
}

#[test]
fn audio_loops_restart_every_pass() {
    let mut audio = slot(TRACK, 0, LaunchMode::Trigger);
    audio.content = RenderLaunchContent::Clip {
        kind: RenderClipKind::Audio {
            channel: 0,
            offset_frames: 0,
            audio: RenderClipAudio::default(),
        },
        length: Tick(96),
    };
    let mut song = grid(vec![audio]);
    song.channels[0].sample = Some(dc(1_000));
    let mut rig = Rig::new(song);
    rig.send(press(TRACK, 0));
    let out = rig.left(96 * TICK * 3);
    for pass in 0..3 {
        let start = pass * 96 * TICK;
        assert!(out[start + 500] > 0.1, "pass {pass}");
        assert_eq!(first_sound(&out[start + 2_000..start + 96 * TICK]), None);
    }
}

#[test]
fn edits_reach_a_playing_slot_and_removing_it_ends_it() {
    let mut rig = Rig::new(grid(vec![slot(TRACK, 0, LaunchMode::Trigger)]));
    rig.send(press(TRACK, 0));
    rig.left(SHORT * 2);
    let mut edited = grid(vec![slot(TRACK, 0, LaunchMode::Trigger)]);
    edited.patterns[0].notes = vec![note(96, 24, 0)];
    rig.send(EngineCommand::SwapSong(Box::new(edited)));
    assert_eq!(
        first_sound(&rig.left(BAR_FRAMES)),
        Some(96 * TICK - SHORT * 2)
    );
    rig.send(EngineCommand::SwapSong(Box::new(grid(Vec::new()))));
    rig.left(TICK);
    let state = rig.state();
    assert!(state.launch.lane(TRACK).is_none());
    assert_eq!(state.launch.ended_count, 1);
}

#[test]
fn a_muted_track_keeps_time_in_silence() {
    let muted = RenderLaunchSlot {
        muted: true,
        ..slot(TRACK, 0, LaunchMode::Trigger)
    };
    let mut rig = Rig::new(grid(vec![muted]));
    rig.send(press(TRACK, 0));
    assert_eq!(first_sound(&rig.left(BAR_FRAMES + SHORT)), None);
    rig.send(EngineCommand::SwapSong(Box::new(grid(vec![slot(
        TRACK,
        0,
        LaunchMode::Trigger,
    )]))));
    assert_eq!(first_sound(&rig.left(BAR_FRAMES)), Some(BAR_FRAMES - SHORT));
}

#[test]
fn stop_ends_every_launch_and_the_song_end_does_not() {
    let mut rig = Rig::new(grid(vec![slot(TRACK, 0, LaunchMode::Trigger)]));
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(press(TRACK, 0));
    rig.left(BAR_FRAMES * 3);
    let state = rig.state();
    assert!(state.playing);
    assert_eq!(state.playhead, Tick(BAR * 3));
    rig.send(EngineCommand::Stop);
    rig.left(TICK);
    let state = rig.state();
    assert!(!state.playing);
    let span = state.launch.ended_since(0).next().unwrap();
    assert_eq!((span.start, span.end), (Tick(0), Tick(BAR * 3)));
}
