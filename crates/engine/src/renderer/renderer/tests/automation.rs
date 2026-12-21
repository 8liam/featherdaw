use std::sync::Arc;

use studio_core::{
    AutomationPoint, AutomationScale, CurveShape, EngineCommand, PlayMode, RenderAutomation,
    RenderAutomationSpan, RenderAutomationTarget, RenderEffect, RenderSend, Tick,
};
use studio_plugin::{EventKind, ParamId};

use super::fixture::{BAR, LEVEL, RATE, Rig, TICK, first_sound, note, song, track};
use super::processors::{Log, Probe, install, instrument_song};
use crate::config::{AUTOMATION_INTERVAL_FRAMES, FRAME_EPSILON};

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
    // Tick 2 is frame 500: the jump lands on its own sample.
    assert_eq!(sent[1], (500, 0.75));
}

/// Every value a lane sends matches the analytic curve at its frame, and
/// every jump of a stepped shape arrives on the first frame at or after it.
fn assert_sample_accurate(shape: CurveShape, tension: f32) {
    let log = Log::default();
    let mut song = instrument_song(Vec::new());
    let mut start = point(0, 0.1, shape);
    start.tension = tension;
    let points = vec![start, point(BAR, 0.9, CurveShape::Single)];
    let scale = AutomationScale::Linear { min: 0.0, max: 1.0 };
    let target = RenderAutomationTarget::Processor {
        slot: 0,
        param: ParamId(0),
    };
    song.automation = vec![lane(target, scale, 0, 2 * BAR, points.clone())];
    let mut rig = Rig::new(song);
    install(&mut rig, 0, Probe::boxed(&log, false, 1.0, 0.0));
    play_song(&mut rig);
    rig.left(BAR as usize * TICK + 256);
    let sent = params(&log);
    assert!(sent.len() >= 2, "{shape:?}: {sent:?}");
    for (frame, value) in &sent {
        let tick = *frame as f64 / TICK as f64;
        // The engine reads a hair past the frame so jumps land on it.
        let exact = studio_core::value_at(&points, tick + FRAME_EPSILON / TICK as f64).unwrap();
        assert!(
            (value - f64::from(exact)).abs() < 1e-6,
            "{shape:?} frame {frame}: {value} vs {exact}"
        );
    }
    let mut edge = 0.0;
    while let Some(next) = studio_core::next_change(&points, edge) {
        let frame = (next * TICK as f64).ceil() as u64;
        let exact = f64::from(studio_core::value_at(&points, next).unwrap());
        let before = f64::from(studio_core::value_at(&points, next - 1e-3).unwrap());
        edge = next;
        if (exact - before).abs() < 1e-3 {
            // Not a jump: the curve was already there.
            continue;
        }
        assert!(
            sent.iter()
                .any(|(at, value)| *at == frame && (value - exact).abs() < 1e-6),
            "{shape:?}: no {exact} at frame {frame}: {sent:?}"
        );
    }
}

#[test]
fn every_curve_shape_plays_its_analytic_value_and_jumps_on_time() {
    for (shape, tension) in [
        (CurveShape::Single, 0.6),
        (CurveShape::Single, -0.4),
        (CurveShape::DoubleCurve, 0.5),
        (CurveShape::Smooth, 0.0),
        (CurveShape::Hold, 0.0),
        (CurveShape::Stairs, 0.3),
        (CurveShape::Pulse, -0.2),
    ] {
        assert_sample_accurate(shape, tension);
    }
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

/// The fixture's dry level at master: the sample after the voice's centre pan.
const DRY: f32 = LEVEL * std::f32::consts::FRAC_1_SQRT_2;
/// Frames after the note starts, past the voice's attack.
const SETTLED: usize = 200;

/// The largest change between neighbouring samples from `from` on.
fn largest_step(samples: &[f32], from: usize) -> f32 {
    samples[from..]
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max)
}

/// A hold at `before` then, from `at`, a hold at `after`.
fn switch(before: f32, at: u64, after: f32) -> Vec<AutomationPoint> {
    vec![
        point(0, before, CurveShape::Hold),
        point(at, after, CurveShape::Hold),
    ]
}

#[test]
fn send_automation_ramps_the_send_level() {
    // Track 1 sends to track 2, which plays; its own route goes to a muted track,
    // so master hears only the send.
    let mut sent = song(vec![note(0, BAR, 0)]);
    sent.mixer = vec![track(0), track(3), track(0), track(0)];
    sent.mixer[3].muted = true;
    // The static level matches where the lane starts, so nothing ramps down first.
    sent.mixer[1].sends[0] = Some(RenderSend {
        to: 2,
        level: 0.0,
        sidechain: false,
    });
    let ramp = vec![
        point(0, 0.0, CurveShape::Single),
        point(BAR, 1.0, CurveShape::Single),
    ];
    sent.automation = vec![lane(
        RenderAutomationTarget::MixerSend { track: 1, to: 2 },
        AutomationScale::Linear { min: 0.0, max: 1.0 },
        0,
        BAR,
        ramp,
    )];
    let mut rig = Rig::new(sent);
    play_song(&mut rig);
    let out = rig.left(BAR as usize * TICK / 2);
    let length = (BAR as usize * TICK) as f32;
    for frame in [12_000, 24_000, 36_000, 47_000] {
        let expected = DRY * frame as f32 / length;
        assert!(
            (out[frame] - expected).abs() < 0.005,
            "{frame}: {} vs {expected}",
            out[frame]
        );
    }
    assert!(
        out[SETTLED..]
            .windows(2)
            .all(|pair| pair[1] >= pair[0] - 1e-6)
    );
    assert!(largest_step(&out, SETTLED) < DRY / 1_000.0);
}

#[test]
fn slot_mix_automation_crossfades_to_the_wet_signal() {
    let log = Log::default();
    let mut mixed = song(vec![note(0, BAR, 0)]);
    mixed.mixer[1].effects[0] = Some(RenderEffect::on(0, 0.0));
    mixed.automation = vec![lane(
        RenderAutomationTarget::EffectMix { track: 1, index: 0 },
        AutomationScale::Linear { min: 0.0, max: 1.0 },
        0,
        BAR,
        switch(0.0, 8, 1.0),
    )];
    let mut rig = Rig::new(mixed);
    // A silent effect, so the wet share takes the level down.
    install(&mut rig, 0, Probe::boxed(&log, true, 0.0, 0.0));
    play_song(&mut rig);
    let out = rig.left(4_000);
    let at = 8 * TICK;
    assert!((out[at - 1] - DRY).abs() < 1e-4, "{}", out[at - 1]);
    assert!(out[at + 1_000].abs() < 1e-6, "{}", out[at + 1_000]);
    // The step is spread over the 10 ms ramp, not taken in one sample.
    let fade = &out[at..at + 480];
    assert!(
        fade.iter()
            .any(|sample| *sample > DRY * 0.4 && *sample < DRY * 0.6)
    );
    assert!(largest_step(&out, SETTLED) < DRY / 100.0);
}

#[test]
fn switching_a_slot_off_and_on_does_not_click() {
    let log = Log::default();
    let mut switched = song(vec![note(0, BAR, 0)]);
    switched.mixer[1].effects[0] = Some(RenderEffect::on(0, 1.0));
    // On, off at tick 4, back on at tick 12.
    let points = vec![
        point(0, 1.0, CurveShape::Hold),
        point(4, 0.0, CurveShape::Hold),
        point(12, 1.0, CurveShape::Hold),
    ];
    switched.automation = vec![lane(
        RenderAutomationTarget::EffectEnabled { track: 1, index: 0 },
        AutomationScale::Linear { min: 0.0, max: 1.0 },
        0,
        BAR,
        points,
    )];
    let mut rig = Rig::new(switched);
    install(&mut rig, 0, Probe::boxed(&log, true, 0.0, 0.0));
    play_song(&mut rig);
    let out = rig.left(5_000);
    // The silent effect runs, then is bypassed, then runs again.
    assert!(out[4 * TICK - 1].abs() < 1e-6, "{}", out[4 * TICK - 1]);
    assert!(
        (out[12 * TICK - 1] - DRY).abs() < 1e-4,
        "{}",
        out[12 * TICK - 1]
    );
    assert!(out[4_900].abs() < 1e-6, "{}", out[4_900]);
    // A hard switch would step by the whole dry level.
    assert!(largest_step(&out, SETTLED) < DRY / 100.0);
}

#[test]
fn a_disabled_slot_fades_in_when_it_is_switched_on() {
    let log = Log::default();
    let mut switched = song(vec![note(0, BAR, 0)]);
    switched.mixer[1].effects[0] = Some(RenderEffect {
        slot: 0,
        mix: 1.0,
        enabled: false,
    });
    switched.automation = vec![lane(
        RenderAutomationTarget::EffectEnabled { track: 1, index: 0 },
        AutomationScale::Linear { min: 0.0, max: 1.0 },
        4,
        BAR,
        vec![point(0, 1.0, CurveShape::Hold)],
    )];
    let mut rig = Rig::new(switched);
    install(&mut rig, 0, Probe::boxed(&log, true, 0.0, 0.0));
    play_song(&mut rig);
    let out = rig.left(3_000);
    assert!(
        (out[4 * TICK - 1] - DRY).abs() < 1e-4,
        "{}",
        out[4 * TICK - 1]
    );
    assert!(out[2_900].abs() < 1e-6, "{}", out[2_900]);
    assert!(largest_step(&out, SETTLED) < DRY / 100.0);
}
