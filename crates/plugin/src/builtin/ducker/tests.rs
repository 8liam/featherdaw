use super::config::*;
use super::ducker::factory;
use super::layout::duck_curve;
use crate::builtin::test_support::*;
use crate::param::ParamId;
use crate::processor::TransportInfo;
use crate::registry::{ProcessorFactory, Readout};
use crate::state::ProcessorState;

/// Frames in one beat at 120 BPM.
const BEAT: usize = SAMPLE_RATE as usize / 2;

/// A hard gate with no smoothing, so the output is exactly the curve.
fn gate() -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(SHAPE, SHAPE_GATE as f64);
    rig.set(ATTACK, 0.0);
    rig.set(RELEASE, 0.0);
    rig
}

fn playing(position_beats: f64) -> TransportInfo {
    TransportInfo {
        playing: true,
        tempo: 120.0,
        position_beats,
        beats_per_bar: 4,
    }
}

/// Renders `input` block by block from `start` beats with the song playing,
/// and returns the output and each frame's song position.
fn play(rig: &mut Rig, input: &[f32], start: f64) -> (Vec<f32>, Vec<f64>) {
    let step = 120.0 / 60.0 / f64::from(SAMPLE_RATE);
    let (mut output, mut beats) = (Vec::new(), Vec::new());
    let mut position = start;
    for chunk in input.chunks(BLOCK) {
        rig.transport = playing(position);
        output.extend(rig.mono(chunk));
        beats.extend((0..chunk.len()).map(|frame| position + frame as f64 * step));
        position += chunk.len() as f64 * step;
    }
    (output, beats)
}

/// Frames where the output disagrees with a gate of `length` beats.
fn gate_misses(output: &[f32], beats: &[f64], length: f64) -> usize {
    output
        .iter()
        .zip(beats)
        .filter(|(out, beat)| {
            let down = beat.rem_euclid(1.0) < length;
            let expected = if down { 0.0 } else { 1.0 };
            (**out - expected).abs() > 1.0e-6
        })
        .count()
}

#[test]
fn silence_stays_silent() {
    let mut rig = Rig::new(&factory());
    let (output, _) = play(&mut rig, &vec![0.0; BEAT * 2], 0.0);
    assert!(output.iter().all(|sample| *sample == 0.0));
}

#[test]
fn the_gate_is_locked_to_the_song_beat() {
    let mut rig = gate();
    let (output, beats) = play(&mut rig, &vec![1.0; BEAT * 4], 0.3);
    // A frame either side of each edge may round the other way.
    let misses = gate_misses(&output, &beats, f64::from(GATE_LENGTH));
    assert!(misses <= 8, "{misses} frames off the beat");
}

#[test]
fn a_seek_moves_the_cycle_with_the_song() {
    let mut rig = gate();
    play(&mut rig, &vec![1.0; BEAT], 0.0);
    // Jump to the middle of beat 7: the gate is open right away.
    let (output, beats) = play(&mut rig, &vec![1.0; BEAT], 7.5);
    assert!((output[0] - 1.0).abs() < 1.0e-6, "{}", output[0]);
    assert!(gate_misses(&output, &beats, f64::from(GATE_LENGTH)) <= 4);
}

#[test]
fn rate_and_offset_shift_the_cycle() {
    let mut rig = gate();
    rig.set(RATE, 4.0); // 1/8: two cycles a beat.
    let (output, beats) = play(&mut rig, &vec![1.0; BEAT * 2], 0.0);
    let halves: Vec<f64> = beats.iter().map(|beat| beat * 2.0).collect();
    assert!(gate_misses(&output, &halves, f64::from(GATE_LENGTH)) <= 8);
    let mut rig = gate();
    rig.set(OFFSET, 0.5);
    let (output, beats) = play(&mut rig, &vec![1.0; BEAT * 2], 0.0);
    let shifted: Vec<f64> = beats.iter().map(|beat| beat - 0.5).collect();
    assert!(gate_misses(&output, &shifted, f64::from(GATE_LENGTH)) <= 8);
}

#[test]
fn depth_scales_the_duck() {
    let mut rig = gate();
    rig.set(DEPTH, 0.5);
    let (output, _) = play(&mut rig, &vec![1.0; BEAT], 0.0);
    assert!((output[10] - 0.5).abs() < 1.0e-6, "{}", output[10]);
    assert!((output[BEAT * 3 / 4] - 1.0).abs() < 1.0e-6);
    rig.set(DEPTH, 0.0);
    let input = noise(0.5, BEAT, 3);
    let (output, _) = play(&mut rig, &input, 0.0);
    assert_eq!(output, input);
}

#[test]
fn pump_ducks_on_the_beat_and_recovers_between() {
    let mut rig = Rig::new(&factory());
    let input = sine(220.0, 0.5, BEAT * 2);
    let (output, _) = play(&mut rig, &input, 0.0);
    assert_finite(&output);
    let early = rms(&output[BEAT..BEAT + BEAT / 10]);
    let late = rms(&output[BEAT + BEAT * 8 / 10..BEAT * 2]);
    assert!(
        late > 0.3 && early < late / 4.0,
        "early {early} late {late}"
    );
}

#[test]
fn release_smooths_the_gate_edge() {
    let mut rig = gate();
    rig.set(RELEASE, 20.0);
    let (output, _) = play(&mut rig, &vec![1.0; BEAT], 0.0);
    let edge = (f64::from(GATE_LENGTH) * BEAT as f64) as usize;
    // Half the release time after the edge: 1 - e^-0.5 of the way up.
    let after = output[edge + 480];
    assert!(after > 0.3 && after < 0.5, "{after}");
}

#[test]
fn sidechain_hits_start_a_cycle_and_it_holds_open_after() {
    let mut rig = gate();
    assert!(rig.processor.sidechain_input());
    rig.set(MODE, MODE_SIDECHAIN as f64);
    let frames = BEAT * 3;
    let input = vec![1.0; frames];
    let mut key = vec![0.0; frames];
    // Hits off the beat grid, at 0.2 and 1.7 beats.
    let hits = [BEAT / 5, BEAT * 17 / 10];
    for hit in hits {
        key[hit..hit + 200].fill(1.0);
    }
    rig.transport = playing(0.0);
    let output = rig.mono_keyed(&input, &key);
    let down = (f64::from(GATE_LENGTH) * BEAT as f64) as usize;
    for hit in hits {
        assert!((output[hit - 2] - 1.0).abs() < 1.0e-6, "open before {hit}");
        assert!(output[hit + 1] < 1.0e-6, "down after {hit}");
        assert!(output[hit + down - 4] < 1.0e-6, "held down {hit}");
        assert!(
            (output[hit + down + 4] - 1.0).abs() < 1.0e-6,
            "back up {hit}"
        );
    }
    // Once the cycle ends it stays open until the next hit.
    assert!((output[hits[0] + BEAT] - 1.0).abs() < 1.0e-6);
    assert!((output[frames - 1] - 1.0).abs() < 1.0e-6);
    // With no key arriving nothing triggers.
    rig.reset();
    let unkeyed = rig.mono(&input);
    assert!(unkeyed.iter().all(|sample| (*sample - 1.0).abs() < 1.0e-6));
}

#[test]
fn a_quiet_key_under_the_threshold_does_not_trigger() {
    let mut rig = gate();
    rig.set(MODE, MODE_SIDECHAIN as f64);
    rig.set(THRESHOLD, -20.0);
    let input = vec![1.0; BEAT];
    let key = sine(60.0, 0.05, BEAT);
    let output = rig.mono_keyed(&input, &key);
    assert!(output.iter().all(|sample| (*sample - 1.0).abs() < 1.0e-6));
}

#[test]
fn the_readout_reports_gain_and_the_playhead() {
    let instance = factory()
        .create(&ProcessorState::default())
        .expect("creates");
    let mut rig = Rig::from_processor(instance.processor, SAMPLE_RATE);
    rig.set(SHAPE, SHAPE_GATE as f64);
    rig.set(ATTACK, 0.0);
    play(&mut rig, &vec![1.0; BLOCK], 0.0);
    let Some(Readout::Gain(readout)) = instance.controller.readout() else {
        unreachable!("a ducker always reports gain");
    };
    let meter = readout.meters[0].expect("gain meter");
    assert_eq!(meter.label, METER_LABELS[0]);
    assert!(meter.db < -60.0, "{}", meter.db);
    let cycle = readout.cycle.expect("playing");
    assert!((f64::from(cycle) - BLOCK as f64 / BEAT as f64).abs() < 1.0e-3);
}

#[test]
fn the_editor_curve_follows_shape_and_depth() {
    let instance = factory()
        .create(&ProcessorState::default())
        .expect("creates");
    let params = instance.controller.params().to_vec();
    let default = |id: ParamId| {
        params
            .iter()
            .find(|param| param.id == id)
            .map_or(0.0, |param| param.default)
    };
    let pump = duck_curve(&default);
    assert!(pump[0][1] < 0.05 && (pump[pump.len() - 1][1] - 1.0).abs() < 1.0e-3);
    let half = |id: ParamId| if id.0 == DEPTH { 0.5 } else { default(id) };
    assert!((duck_curve(&half)[0][1] - 0.5).abs() < 0.03);
    assert!(
        pump.iter()
            .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
    );
}

#[test]
fn custom_points_are_dragged_on_a_curve_through_them() {
    use super::ducker::point_id;
    use crate::layout::{CurveHandle, Display, Item};
    let params = factory()
        .create(&ProcessorState::default())
        .expect("ducker builds")
        .controller
        .params()
        .to_vec();
    let layout = crate::builtin::editor_layout(DUCKER_ID, &params);
    let found: Vec<_> = layout
        .tabs
        .iter()
        .flat_map(|tab| &tab.sections)
        .flat_map(|section| section.rows.iter().flatten())
        .filter_map(|item| match item {
            Item::Display(Display::Points { draw, handles }) => Some((*draw, handles.clone())),
            _ => None,
        })
        .collect();
    assert_eq!(found.len(), 1, "one point curve");
    let (draw, handles) = &found[0];
    let expected: Vec<_> = (0..CUSTOM_POINTS)
        .map(|index| CurveHandle {
            x: ParamId(point_id(index, 0)),
            y: ParamId(point_id(index, 1)),
        })
        .collect();
    assert_eq!(handles, &expected);
    // Shape and depth are not custom: the picture still shows the points.
    let points = [[0.05, 0.2], [0.3, 0.6], [0.5, 0.9], [0.8, 0.4]];
    let value = |id: ParamId| match id.0 {
        SHAPE => SHAPE_PUMP as f64,
        DEPTH => 0.5,
        id if id >= POINT_BASE => {
            let offset = (id - POINT_BASE) as usize;
            points[offset / 2][offset % 2]
        }
        _ => 0.0,
    };
    let curve = draw(&value);
    for [time, level] in points {
        let nearest = curve
            .iter()
            .min_by(|a, b| {
                (a[0] - time as f32)
                    .abs()
                    .total_cmp(&(b[0] - time as f32).abs())
            })
            .expect("curve has points");
        let step = 1.0 / CURVE_POINTS as f32;
        assert!((nearest[0] - time as f32).abs() <= step);
        assert!(
            (nearest[1] - level as f32).abs() < 0.02,
            "{nearest:?} vs {level}"
        );
    }
}
