use super::config::*;
use super::layout::{left_curve, right_curve};
use super::tremolo::factory;
use crate::builtin::test_support::*;
use crate::param::ParamId;
use crate::processor::TransportInfo;

const FRAMES: usize = 48_000;
/// Index of 1/4 in the synced note choices.
const SYNC_QUARTER: f64 = 8.0;
/// Frames the declick glide needs to settle well inside.
const SETTLE: usize = 480;

fn playing(position_beats: f64, tempo: f64) -> TransportInfo {
    TransportInfo {
        playing: true,
        tempo,
        position_beats,
        beats_per_bar: 4,
    }
}

/// Renders `input` on both channels block by block from `start` beats with
/// the song playing at `tempo`, and returns both outputs.
fn play(rig: &mut Rig, input: &[f32], start: f64, tempo: f64) -> [Vec<f32>; 2] {
    let step = tempo / 60.0 / f64::from(SAMPLE_RATE);
    let (mut left, mut right) = (Vec::new(), Vec::new());
    let mut position = start;
    for chunk in input.chunks(BLOCK) {
        rig.transport = playing(position, tempo);
        let [l, r] = rig.run(chunk, chunk);
        left.extend(l);
        right.extend(r);
        position += chunk.len() as f64 * step;
    }
    [left, right]
}

fn rig_with(params: &[(u32, f64)]) -> Rig {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    rig
}

fn argmin(samples: &[f32]) -> usize {
    samples
        .iter()
        .enumerate()
        .min_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(index, _)| index)
}

fn argmax(samples: &[f32]) -> usize {
    samples
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(index, _)| index)
}

#[test]
fn silence_in_gives_silence_out_in_every_shape_and_mode() {
    for mode in 0..MODE_LABELS.len() {
        for shape in 0..SHAPE_LABELS.len() {
            let mut rig = rig_with(&[
                (MODE, mode as f64),
                (SHAPE, shape as f64),
                (DEPTH, 1.0),
                (OUTPUT, OUTPUT_RANGE.1),
            ]);
            let [left, right] = rig.run(&vec![0.0; FRAMES], &vec![0.0; FRAMES]);
            assert!(left.iter().chain(&right).all(|sample| *sample == 0.0));
        }
    }
}

#[test]
fn a_synced_cycle_lands_on_the_beat_grid() {
    let dc = vec![1.0_f32; FRAMES];
    let mut rig = rig_with(&[(SYNC, SYNC_QUARTER), (DEPTH, 1.0)]);
    // 120 BPM, one cycle a beat: the sine peaks a quarter beat in (6000
    // frames) and dips at three quarters (18000), less the declick lag.
    let [left, _] = play(&mut rig, &dc, 0.0, 120.0);
    let beat = &left[..24_000];
    assert!(argmax(beat).abs_diff(6_000) < 100, "{}", argmax(beat));
    assert!(argmin(beat).abs_diff(18_000) < 100, "{}", argmin(beat));
    assert!(left[18_000] < 0.01, "{}", left[18_000]);
    // Starting half a beat in, the dip is a quarter beat away.
    rig.reset();
    let [left, _] = play(&mut rig, &dc, 0.5, 120.0);
    assert!(argmin(&left[..12_000]).abs_diff(6_000) < 100);
    // At 60 BPM a beat is twice as long.
    rig.reset();
    let long = vec![1.0_f32; FRAMES * 2];
    let [left, _] = play(&mut rig, &long, 0.0, 60.0);
    assert!(argmin(&left[..FRAMES]).abs_diff(36_000) < 100);
}

#[test]
fn a_seek_resyncs_the_cycle() {
    let mut rig = rig_with(&[(SYNC, SYNC_QUARTER), (DEPTH, 1.0)]);
    let dc = vec![1.0_f32; FRAMES / 2];
    play(&mut rig, &dc, 0.0, 120.0);
    // Jump to a quarter beat in: the peak.
    let [left, _] = play(&mut rig, &dc, 3.25, 120.0);
    assert!(left[SETTLE] > 0.99, "{}", left[SETTLE]);
}

#[test]
fn free_rate_sets_the_period() {
    let mut rig = rig_with(&[(SYNC, 0.0), (RATE, 2.0), (DEPTH, 1.0)]);
    let output = rig.mono(&vec![1.0_f32; FRAMES]);
    // 2 Hz from phase 0: dips at 0.375 s and 0.875 s.
    assert!(argmin(&output[..24_000]).abs_diff(18_000) < 100);
    assert!(argmin(&output[24_000..]).abs_diff(18_000) < 100);
}

#[test]
fn smooth_softens_the_square() {
    let steepest = |smooth: f64| {
        let mut rig = rig_with(&[
            (SYNC, 0.0),
            (RATE, 4.0),
            (SHAPE, SHAPE_SQUARE as f64),
            (SMOOTH, smooth),
            (DEPTH, 1.0),
        ]);
        let output = rig.mono(&vec![1.0_f32; FRAMES]);
        output
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0, f32::max)
    };
    let (hard, soft) = (steepest(0.0), steepest(1.0));
    // Even hard, the declick keeps a step under a whole swing a frame.
    assert!(hard < 0.1, "hard {hard}");
    assert!(soft < hard / 10.0, "soft {soft} hard {hard}");
}

#[test]
fn sample_and_hold_steps_once_a_cycle_and_repeats() {
    let render = |rig: &mut Rig| rig.mono(&vec![1.0_f32; FRAMES]);
    let mut rig = rig_with(&[
        (SYNC, 0.0),
        (RATE, 4.0),
        (SHAPE, SHAPE_HOLD as f64),
        (SMOOTH, 0.0),
        (DEPTH, 1.0),
    ]);
    let first = render(&mut rig);
    let cycle = FRAMES / 4;
    let levels: Vec<f32> = (0..4).map(|n| first[n * cycle + cycle / 2]).collect();
    for n in 0..4 {
        let held = &first[n * cycle + SETTLE..(n + 1) * cycle];
        let spread = held
            .iter()
            .fold(0.0_f32, |s, v| s.max((v - levels[n]).abs()));
        assert!(spread < 1.0e-4, "cycle {n} moves {spread}");
    }
    assert!(
        levels
            .windows(2)
            .any(|pair| (pair[0] - pair[1]).abs() > 0.05)
    );
    rig.reset();
    assert_eq!(render(&mut rig), first);
}

#[test]
fn stereo_phase_offsets_the_right_channel() {
    let mut rig = rig_with(&[(SYNC, 0.0), (RATE, 2.0), (DEPTH, 1.0), (PHASE, 0.5)]);
    let dc = vec![1.0_f32; FRAMES / 2];
    let [left, right] = rig.run(&dc, &dc);
    // Half a cycle apart: the left dips where the right peaks.
    assert!(argmin(&left).abs_diff(argmax(&right)) < 100);
    let mut rig = rig_with(&[(SYNC, 0.0), (DEPTH, 1.0)]);
    let [left, right] = rig.run(&dc, &dc);
    assert_eq!(left, right);
}

#[test]
fn auto_pan_keeps_constant_power() {
    let mut rig = rig_with(&[
        (MODE, MODE_PAN as f64),
        (SYNC, 0.0),
        (RATE, 3.0),
        (DEPTH, 1.0),
    ]);
    let dc = vec![1.0_f32; FRAMES];
    let [left, right] = rig.run(&dc, &dc);
    for (l, r) in left.iter().zip(&right).skip(SETTLE) {
        let power = l * l + r * r;
        assert!((power - 2.0).abs() < 0.02, "{power}");
    }
    assert!(peak(&left) > 1.4 && left.iter().copied().fold(1.0, f32::min) < 0.05);
    let mut rig = rig_with(&[(MODE, MODE_PAN as f64), (DEPTH, 0.0)]);
    let [left, right] = rig.run(&dc, &dc);
    assert!(left.iter().chain(&right).all(|s| (s - 1.0).abs() < 1.0e-6));
}

#[test]
fn noise_then_silence_stays_finite_without_subnormals() {
    for shape in 0..SHAPE_LABELS.len() {
        let mut rig = rig_with(&[(SHAPE, shape as f64), (DEPTH, 1.0), (SMOOTH, 1.0)]);
        let mut input = noise(1.0, FRAMES, 11);
        input.extend(vec![0.0; FRAMES]);
        let output = rig.mono(&input);
        assert_finite(&output);
        assert_no_subnormals(&output);
        assert!(output[FRAMES..].iter().all(|sample| *sample == 0.0));
    }
}

#[test]
fn the_pictures_follow_shape_and_phase() {
    let value = |shape: usize, phase: f64| {
        move |id: ParamId| match id.0 {
            SHAPE => shape as f64,
            DEPTH => 1.0,
            PHASE => phase,
            SMOOTH => 0.5,
            _ => 0.0,
        }
    };
    for shape in 0..SHAPE_LABELS.len() {
        let read = value(shape, 0.25);
        let (left, right) = (left_curve(&read), right_curve(&read));
        assert_eq!(left.len(), CURVE_POINTS + 1);
        for points in [&left, &right] {
            assert!(
                points
                    .iter()
                    .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
            );
        }
    }
    let read = value(SHAPE_SINE, 0.5);
    let (left, right) = (left_curve(&read), right_curve(&read));
    let quarter = CURVE_POINTS / (4 * PREVIEW_CYCLES);
    assert!(left[quarter][1] > 0.99 && right[quarter][1] < 0.01);
}
