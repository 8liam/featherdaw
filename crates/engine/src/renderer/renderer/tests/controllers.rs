//! Internal controllers: LFO, envelope, keyboard, formula and X-Y outputs.

use std::sync::Arc;

use studio_core::{
    AutomationPoint, AutomationScale, CurveShape, EngineCommand, Lfo, LfoShape,
    RenderAutomationTarget, RenderController, RenderControllerKind, RenderControllerTarget,
    RenderSong, Tick,
};

use super::fixture::{Rig, TICK, note, song};

const TOLERANCE: f32 = 0.02;

fn link(output: u8, target: RenderAutomationTarget) -> RenderControllerTarget {
    RenderControllerTarget {
        output,
        target,
        scale: AutomationScale::Linear { min: 0.0, max: 1.0 },
        min: 0.0,
        max: 1.0,
        curve: 0.0,
    }
}

fn controlled(notes: Vec<studio_core::RenderNote>, controller: RenderController) -> RenderSong {
    let mut song = song(notes);
    song.controllers.push(controller);
    song
}

fn volume(rig: &Rig, track: usize) -> f32 {
    rig.renderer
        .mixer
        .settings(track)
        .map_or(-1.0, |strip| strip.volume)
}

fn pan(rig: &Rig, track: usize) -> f32 {
    rig.renderer
        .mixer
        .settings(track)
        .map_or(-2.0, |strip| strip.pan)
}

fn close(value: f32, expected: f32) {
    assert!(
        (value - expected).abs() < TOLERANCE,
        "{value} != {expected}"
    );
}

/// A peak controller on a silent track that only adds its LFO to 0.5.
fn lfo_only(lfo: Lfo) -> RenderController {
    RenderController {
        kind: RenderControllerKind::Peak {
            source: 2,
            base: 0.5,
            volume: 0.0,
            tension: 0.0,
            attack_ms: 0.0,
            release_ms: 0.0,
        },
        lfo,
        targets: vec![link(0, RenderAutomationTarget::MixerVolume(2))],
    }
}

fn saw(amount: f32, speed_hz: f32, sync_beats: Option<f32>) -> Lfo {
    Lfo {
        shape: LfoShape::Saw,
        speed_hz,
        sync_beats,
        amount,
    }
}

#[test]
fn a_synced_lfo_follows_the_playhead_beat() {
    // Saw at half depth on 0.5 reads the phase itself.
    let mut rig = Rig::playing(controlled(vec![], lfo_only(saw(0.5, 1.0, Some(1.0)))));
    rig.stereo(24 * TICK);
    close(volume(&rig, 2), 0.25);
    rig.stereo(24 * TICK);
    close(volume(&rig, 2), 0.5);
    // A two-beat cycle is half as far through after the same time.
    let mut rig = Rig::playing(controlled(vec![], lfo_only(saw(0.5, 1.0, Some(2.0)))));
    rig.stereo(48 * TICK);
    close(volume(&rig, 2), 0.25);
}

#[test]
fn a_stopped_lfo_runs_free_or_at_the_tempo() {
    // 2 Hz for 0.125 s is a quarter cycle.
    let mut rig = Rig::new(controlled(vec![], lfo_only(saw(0.5, 2.0, None))));
    rig.stereo(6_000);
    close(volume(&rig, 2), 0.25);
    // 120 BPM is two beats a second: a one-beat cycle moves as fast.
    let mut rig = Rig::new(controlled(vec![], lfo_only(saw(0.5, 0.1, Some(1.0)))));
    rig.stereo(6_000);
    close(volume(&rig, 2), 0.25);
    // A square is high for the first half of the cycle.
    let square = Lfo {
        shape: LfoShape::Square,
        ..saw(0.5, 2.0, None)
    };
    let mut rig = Rig::new(controlled(vec![], lfo_only(square)));
    rig.stereo(6_000);
    close(volume(&rig, 2), 1.0);
}

fn point(time: u64, value: f32) -> AutomationPoint {
    AutomationPoint {
        time: Tick(time),
        value,
        shape: CurveShape::Single,
        tension: 0.0,
    }
}

fn envelope(points: Vec<AutomationPoint>, sustain: Option<usize>) -> RenderController {
    RenderController {
        kind: RenderControllerKind::Envelope {
            channel: Some(0),
            points: Arc::from(points),
            sustain,
        },
        lfo: Lfo::default(),
        targets: vec![link(0, RenderAutomationTarget::MixerVolume(2))],
    }
}

#[test]
fn notes_restart_the_envelope() {
    let decay = envelope(vec![point(0, 1.0), point(96, 0.0)], None);
    let mut rig = Rig::playing(controlled(vec![note(192, 24, 0)], decay));
    // Before the first note it rests at its last value.
    rig.stereo(192 * TICK);
    close(volume(&rig, 2), 0.0);
    rig.stereo(48 * TICK);
    close(volume(&rig, 2), 0.5);
    rig.stereo(96 * TICK);
    close(volume(&rig, 2), 0.0);
}

#[test]
fn the_envelope_holds_its_sustain_point_while_the_note_is_held() {
    // A slow release, so a block of timing slack barely moves it.
    let shape = envelope(
        vec![point(0, 0.0), point(48, 1.0), point(432, 0.0)],
        Some(1),
    );
    let mut rig = Rig::playing(controlled(vec![note(0, 192, 0)], shape));
    rig.stereo(24 * TICK);
    close(volume(&rig, 2), 0.5);
    rig.stereo(150 * TICK);
    close(volume(&rig, 2), 1.0);
    // The note ends at tick 192, then the release runs on from the hold.
    rig.stereo(18 * TICK + 192 * TICK);
    close(volume(&rig, 2), 0.5);
}

#[test]
fn a_keyboard_controller_reads_pitch_and_velocity() {
    let keyboard = RenderController {
        kind: RenderControllerKind::Keyboard {
            channel: Some(0),
            key_low: 60,
            key_high: 84,
        },
        lfo: Lfo::default(),
        targets: vec![
            link(0, RenderAutomationTarget::MixerVolume(1)),
            link(1, RenderAutomationTarget::MixerVolume(2)),
        ],
    };
    let mut rig = Rig::new(controlled(vec![], keyboard));
    rig.stereo(512);
    close(volume(&rig, 1), 0.0);
    rig.send(EngineCommand::NoteOn {
        channel: 0,
        key: 72,
        velocity: 0.25,
    });
    rig.stereo(512);
    close(volume(&rig, 1), 0.5);
    close(volume(&rig, 2), 0.25);
}

#[test]
fn an_xy_controller_drives_two_outputs_through_link_ranges() {
    let mut pan_link = link(0, RenderAutomationTarget::MixerPan(1));
    pan_link.scale = AutomationScale::Linear {
        min: -1.0,
        max: 1.0,
    };
    let mut volume_link = link(1, RenderAutomationTarget::MixerVolume(2));
    volume_link.min = 0.5;
    let xy = RenderController {
        kind: RenderControllerKind::Xy { x: 0.25, y: 0.75 },
        lfo: Lfo::default(),
        targets: vec![pan_link, volume_link],
    };
    let mut rig = Rig::new(controlled(vec![], xy));
    rig.stereo(512);
    close(pan(&rig, 1), -0.5);
    close(volume(&rig, 2), 0.875);
}

#[test]
fn a_formula_controller_evaluates_its_inputs_and_beat() {
    let parsed = studio_core::parse_formula("a * 2 + frac(beat) / 4").unwrap();
    let formula = RenderController {
        kind: RenderControllerKind::Formula {
            ops: parsed.ops().to_vec(),
            inputs: [0.3, 0.0, 0.0],
        },
        lfo: Lfo::default(),
        targets: vec![link(0, RenderAutomationTarget::MixerVolume(2))],
    };
    let mut rig = Rig::playing(controlled(vec![], formula));
    rig.stereo(48 * TICK);
    close(volume(&rig, 2), 0.6 + 0.125);
}
