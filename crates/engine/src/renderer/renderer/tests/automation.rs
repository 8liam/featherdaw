use std::sync::Arc;

use studio_core::{
    AutomationPoint, AutomationScale, CurveShape, EngineCommand, PlayMode, RenderAutomation,
    RenderAutomationSpan, RenderAutomationTarget, Tick,
};
use studio_plugin::{EventKind, ParamId};

use super::fixture::{BAR, RATE, Rig, TICK, first_sound, note, song};
use super::processors::{Log, Probe, install, instrument_song};
use crate::config::AUTOMATION_INTERVAL_FRAMES;

fn point(time: u64, value: f32, shape: CurveShape) -> AutomationPoint {
    AutomationPoint {
        time: Tick(time),
        value,
        shape,
        tension: 0.0,
    }
}

fn lane(
    target: RenderAutomationTarget,
    scale: AutomationScale,
    start: u64,
    end: u64,
    points: Vec<AutomationPoint>,
) -> RenderAutomation {
    RenderAutomation {
        target,
        scale,
        spans: vec![RenderAutomationSpan {
            start: Tick(start),
            end: Tick(end),
            offset: Tick::ZERO,
            points: Arc::from(points),
        }],
    }
}

fn params(log: &Log) -> Vec<(u64, f64)> {
    log.lock()
        .unwrap()
        .iter()
        .filter_map(|(frame, kind)| match kind {
            EventKind::Param { value, .. } => Some((*frame, *value)),
            _ => None,
        })
        .collect()
}

fn play_song(rig: &mut Rig) {
    rig.send(EngineCommand::SetPlayMode(PlayMode::Song));
    rig.send(EngineCommand::Play);
}

#[test]
fn a_param_lane_sends_values_at_control_rate_offsets() {
    let log = Log::default();
    let mut song = instrument_song(Vec::new());
    let ramp = vec![
        point(0, 0.0, CurveShape::Single),
        point(BAR, 1.0, CurveShape::Single),
    ];
    let scale = AutomationScale::Linear { min: 0.0, max: 1.0 };
    let target = RenderAutomationTarget::Processor {
        slot: 0,
        param: ParamId(0),
    };
    song.automation = vec![lane(target, scale, 0, BAR, ramp)];
    let mut rig = Rig::new(song);
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    play_song(&mut rig);
    rig.left(1_024);
    let sent = params(&log);
    let frames: Vec<u64> = sent.iter().map(|(frame, _)| *frame).collect();
    let expected: Vec<u64> = (0..1_024 / AUTOMATION_INTERVAL_FRAMES as u64)
        .map(|step| step * AUTOMATION_INTERVAL_FRAMES as u64)
        .collect();
    assert_eq!(frames, expected);
    for (frame, value) in sent {
        let tick = frame as f64 / TICK as f64;
        assert!((value - tick / BAR as f64).abs() < 1e-9, "{frame}: {value}");
    }
}

#[test]
fn values_hold_after_a_clip_and_unchanged_values_are_not_resent() {
    let log = Log::default();
    let mut song = instrument_song(Vec::new());
    let hold = vec![
        point(0, 0.25, CurveShape::Hold),
        point(2, 0.75, CurveShape::Hold),
    ];
    let scale = AutomationScale::Linear { min: 0.0, max: 1.0 };
    let target = RenderAutomationTarget::Processor {
        slot: 0,
        param: ParamId(0),
    };
    // The clip covers ticks 0 to 4; the song runs on for a bar.
    song.automation = vec![lane(target, scale, 0, 4, hold)];
    let mut rig = Rig::new(song.clone());
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    play_song(&mut rig);
    rig.left(RATE as usize / 4);
    rig.send(EngineCommand::SwapSong(Box::new(song)));
    rig.left(512);
    let sent = params(&log);
    assert_eq!(sent.len(), 2, "{sent:?}");
    assert_eq!(sent[0], (0, 0.25));
    // Tick 2 is frame 500, applied at the next control step.
    let step = AUTOMATION_INTERVAL_FRAMES as u64;
    assert_eq!(sent[1], (500_u64.div_ceil(step) * step, 0.75));
}

#[test]
fn tempo_automation_moves_notes_earlier() {
    let mut fast = song(vec![note(96, 24, 0)]);
    // Held at 240 BPM from the start: twice the fixture's 120 BPM.
    let scale = AutomationScale::Linear {
        min: 0.0,
        max: 240.0,
    };
    let at_240 = vec![point(0, 1.0, CurveShape::Hold)];
    fast.automation = vec![lane(RenderAutomationTarget::Tempo, scale, 0, BAR, at_240)];
    let mut rig = Rig::new(fast);
    play_song(&mut rig);
    let out = rig.left(RATE as usize);
    assert_eq!(first_sound(&out), Some(96 * TICK / 2));
}

#[test]
fn pattern_mode_ignores_automation() {
    let log = Log::default();
    let mut song = instrument_song(Vec::new());
    let scale = AutomationScale::Linear { min: 0.0, max: 1.0 };
    let target = RenderAutomationTarget::Processor {
        slot: 0,
        param: ParamId(0),
    };
    song.automation = vec![lane(
        target,
        scale,
        0,
        BAR,
        vec![point(0, 0.5, CurveShape::Hold)],
    )];
    let mut rig = Rig::new(song);
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    rig.send(EngineCommand::Play);
    rig.left(1_024);
    assert!(params(&log).is_empty());
}

#[test]
fn gain_steps_begin_at_their_frame_for_mixer_and_instrument() {
    for target in [
        RenderAutomationTarget::MixerVolume(1),
        RenderAutomationTarget::ChannelVolume(0),
    ] {
        let log = Log::default();
        let mut song = instrument_song(vec![note(0, BAR, 0)]);
        song.automation = vec![lane(
            target,
            AutomationScale::Linear { min: 0.0, max: 1.0 },
            0,
            BAR,
            vec![
                point(0, 1.0, CurveShape::Hold),
                point(1, 0.0, CurveShape::Hold),
            ],
        )];
        let mut rig = Rig::new(song);
        install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
        play_song(&mut rig);
        let out = rig.left(1_024);
        let loud = out[0];
        assert!(loud > 0.0);
        assert!(out[..TICK].iter().all(|sample| *sample == loud));
        assert!(out[TICK + 1] < loud);
        assert_eq!(out[1_023], 0.0);
    }
}

#[test]
fn seeking_before_a_lane_and_switching_to_pattern_restore_static_gain() {
    for target in [
        RenderAutomationTarget::MixerVolume(1),
        RenderAutomationTarget::ChannelVolume(0),
    ] {
        let log = Log::default();
        let mut song = instrument_song(vec![note(0, BAR, 0)]);
        song.automation = vec![lane(
            target,
            AutomationScale::Linear { min: 0.0, max: 1.0 },
            8,
            10,
            vec![point(0, 0.0, CurveShape::Hold)],
        )];
        let mut rig = Rig::new(song);
        install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
        rig.send(EngineCommand::NoteOn {
            channel: 0,
            key: 64,
            velocity: 1.0,
        });
        play_song(&mut rig);
        assert_eq!(rig.left(3_000)[2_999], 0.0);

        rig.send(EngineCommand::SetPosition(Tick::ZERO));
        assert!(rig.left(512)[511] > 0.0);

        // The clip has ended, but its last value still holds at this location.
        rig.send(EngineCommand::SetPosition(Tick(20)));
        assert_eq!(rig.left(512)[511], 0.0);

        rig.send(EngineCommand::SetPlayMode(PlayMode::Pattern));
        assert!(rig.left(512)[511] > 0.0);
    }
}

#[test]
fn song_position_seconds_follow_tempo_automation() {
    let mut ramped = song(Vec::new());
    ramped.song_length = Tick(BAR * 4);
    // 60 to 180 BPM over the first bar, then 180 held.
    let scale = AutomationScale::Linear {
        min: 60.0,
        max: 180.0,
    };
    let ramp = vec![
        point(0, 0.0, CurveShape::Single),
        point(BAR, 1.0, CurveShape::Single),
    ];
    ramped.automation = vec![lane(RenderAutomationTarget::Tempo, scale, 0, BAR, ramp)];
    ramped.tempo_map = studio_core::TempoMap::new(ramped.tempo, ramped.automation.first());
    let mut rig = Rig::new(ramped.clone());
    play_song(&mut rig);
    for half in 1..=6 {
        rig.left(RATE as usize / 2);
        let state = rig.state();
        let rendered = f64::from(half) * 0.5;
        assert!(
            (state.position_seconds - rendered).abs() < 0.005,
            "{} vs {rendered}",
            state.position_seconds
        );
        let tick = ramped.tempo_map.tick_at(state.position_seconds);
        assert!((tick - state.playhead.0 as f64).abs() < 1.5, "{tick}");
    }
    assert_eq!(rig.state().tempo, studio_core::Bpm(180.0));
}
