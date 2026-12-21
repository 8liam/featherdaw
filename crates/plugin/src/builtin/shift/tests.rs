use std::time::Instant;

use super::config::*;
use super::gate::step_id;
use super::presets::{TIME_PRESETS, VOLUME_PRESETS, time_shape, volume_shape};
use super::shape::Shape;
use super::shift::{Envelope, factory, point_id, preset_labels};
use crate::builtin::test_support::*;
use crate::processor::TransportInfo;
use crate::registry::ProcessorFactory;

/// One beat at the fallback 120 BPM.
const BEAT: usize = 24_000;
/// Length index of a 1/4 (one beat) cycle.
const QUARTER: f64 = 2.0;
/// Length index of a one bar cycle.
const BAR: f64 = 4.0;
/// A whole-frame read is exact to well under one frame of the ramp.
const RAMP_TOLERANCE: f32 = 0.05 / RAMP_SCALE;
const RAMP_SCALE: f32 = 100_000.0;
/// Frames skipped on each side of a shape corner.
const EDGE: usize = 4;

fn slot(envelope: Envelope, name: &str) -> f64 {
    preset_labels(envelope)
        .iter()
        .position(|label| *label == name)
        .expect("preset exists") as f64
}

/// A rig with no smoothing, so reads and gates are exact.
fn hard_rig() -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(ATTACK, 0.0);
    rig.set(RELEASE, 0.0);
    rig.set(CROSSFADE, 0.0);
    rig
}

/// Each sample names its frame.
fn ramp(frames: usize) -> Vec<f32> {
    (0..frames).map(|n| n as f32 / RAMP_SCALE).collect()
}

/// Largest step between neighbouring samples.
fn max_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0, |most, pair| most.max((pair[1] - pair[0]).abs()))
}

#[test]
fn each_envelope_has_at_least_36_presets_that_span_the_cycle() {
    for (count, labels) in [
        (TIME_PRESETS.len(), preset_labels(Envelope::Time)),
        (VOLUME_PRESETS.len(), preset_labels(Envelope::Volume)),
    ] {
        assert!(count >= 36, "only {count} presets");
        assert_eq!(labels.len(), count + 1);
    }
    let mut shape = Shape::default();
    let check = |name: &str, shape: &Shape| {
        let points = shape.points();
        assert!(points.len() >= 2, "{name}");
        assert_eq!(points[0].x, 0.0, "{name}");
        // A dropped point past the capacity would cut the cycle short.
        assert!((points[points.len() - 1].x - 1.0).abs() < 1.0e-5, "{name}");
        assert!(
            points.windows(2).all(|pair| pair[0].x <= pair[1].x),
            "{name}"
        );
        for step in 0..=1_000 {
            let value = shape.value(step as f32 / 1_000.0, 0.0);
            assert!((0.0..=1.0).contains(&value), "{name}: {value}");
        }
    };
    for (name, recipe) in TIME_PRESETS {
        time_shape(*recipe, &mut shape);
        check(name, &shape);
    }
    for (name, recipe) in VOLUME_PRESETS {
        volume_shape(*recipe, &mut shape);
        check(name, &shape);
    }
}

#[test]
fn defaults_pass_the_signal_through() {
    let mut rig = Rig::new(&factory());
    let input = noise(0.5, 4 * BEAT, 3);
    let output = rig.mono(&input);
    assert_finite(&output);
    let worst = input
        .iter()
        .zip(&output)
        .fold(0.0_f32, |most, (a, b)| most.max((a - b).abs()));
    assert!(worst < 1.0e-6, "differs by {worst}");
}

#[test]
fn stutter_repeats_the_first_slice_of_each_cycle() {
    let mut rig = hard_rig();
    rig.set(TIME_LENGTH, QUARTER);
    rig.set(TIME_PRESET, slot(Envelope::Time, "Stutter 4"));
    let input = ramp(2 * BEAT);
    let output = rig.mono(&input);
    let quarter = BEAT / 4;
    for (n, out) in output.iter().enumerate() {
        let into = n % quarter;
        if !(EDGE..quarter - EDGE).contains(&into) {
            continue;
        }
        let slice = (n % BEAT) / quarter;
        let expected = input[n - slice * quarter];
        assert!((out - expected).abs() < RAMP_TOLERANCE, "frame {n}");
    }
}

#[test]
fn backspin_plays_the_first_half_backwards() {
    let mut rig = hard_rig();
    rig.set(TIME_LENGTH, QUARTER);
    rig.set(TIME_PRESET, slot(Envelope::Time, "Backspin Half"));
    let input = ramp(2 * BEAT);
    let output = rig.mono(&input);
    for (n, out) in output.iter().enumerate() {
        let start = n / BEAT * BEAT;
        let into = n - start;
        if !(BEAT / 2 + EDGE..BEAT - EDGE).contains(&into) {
            continue;
        }
        // y = 1 - x: reading back from the middle of the cycle to its start.
        let expected = input[start + BEAT - into];
        assert!((out - expected).abs() < RAMP_TOLERANCE, "frame {n}");
    }
    let tail = &output[BEAT / 2 + EDGE..BEAT - EDGE];
    assert!(tail.windows(2).all(|pair| pair[1] < pair[0]));
}

#[test]
fn custom_points_draw_the_volume_shape() {
    let mut rig = hard_rig();
    rig.set(VOLUME_LENGTH, QUARTER);
    rig.set(VOLUME_PRESET, CUSTOM_SLOT as f64);
    rig.set(VOLUME_POINTS, 4.0);
    for (index, (x, y)) in [(0.0, 1.0), (0.5, 1.0), (0.5, 0.0), (1.0, 0.0)]
        .into_iter()
        .enumerate()
    {
        rig.set(point_id(Envelope::Volume, index, POINT_X), x);
        rig.set(point_id(Envelope::Volume, index, POINT_Y), y);
    }
    let output = rig.mono(&vec![1.0; 2 * BEAT]);
    assert!(output[EDGE..BEAT / 2 - EDGE].iter().all(|s| *s == 1.0));
    assert!(
        output[BEAT / 2 + EDGE..BEAT - EDGE]
            .iter()
            .all(|s| *s == 0.0)
    );
}

/// Renders block by block with a playing transport that starts at `tempo`
/// and switches to `then` at frame `switch`. Returns the output and the
/// song position of every frame.
fn play_with_tempo_change(
    rig: &mut Rig,
    input: &[f32],
    tempo: f64,
    then: f64,
    switch: usize,
) -> (Vec<f32>, Vec<f64>) {
    let mut output = Vec::with_capacity(input.len());
    let mut beats = Vec::with_capacity(input.len());
    let mut position = 0.0;
    for (index, chunk) in input.chunks(BLOCK).enumerate() {
        let bpm = if index * BLOCK < switch { tempo } else { then };
        rig.transport = TransportInfo {
            playing: true,
            tempo: bpm,
            position_beats: position,
            beats_per_bar: 4,
        };
        output.extend(rig.mono(chunk));
        let step = bpm / 60.0 / f64::from(SAMPLE_RATE);
        for frame in 0..chunk.len() {
            beats.push(position + frame as f64 * step);
        }
        position += chunk.len() as f64 * step;
    }
    (output, beats)
}

#[test]
fn gate_and_buffer_follow_the_host_through_a_tempo_change() {
    let frames = 4 * BEAT;
    let switch = 2 * BEAT;

    let mut gate = hard_rig();
    gate.set(VOLUME_LENGTH, BAR);
    gate.set(VOLUME_PRESET, slot(Envelope::Volume, "Gate 4"));
    let (output, beats) =
        play_with_tempo_change(&mut gate, &vec![1.0; frames], 120.0, 150.0, switch);
    let mut checked = 0;
    for (n, (out, beat)) in output.iter().zip(&beats).enumerate() {
        let into = beat.rem_euclid(1.0);
        let margin = 2.0 / BEAT as f64;
        if into < margin || (into - 0.5).abs() < margin || into > 1.0 - margin {
            continue;
        }
        let expected = if into < 0.5 { 1.0 } else { 0.0 };
        assert_eq!(*out, expected, "frame {n} at beat {beat}");
        checked += 1;
    }
    assert!(checked > frames * 9 / 10);

    let mut stutter = hard_rig();
    stutter.set(TIME_LENGTH, QUARTER);
    stutter.set(TIME_PRESET, slot(Envelope::Time, "Stutter 4"));
    let input = ramp(frames);
    let (output, beats) = play_with_tempo_change(&mut stutter, &input, 120.0, 150.0, switch);
    for (n, (out, beat)) in output.iter().zip(&beats).enumerate() {
        let bpm = if n / BLOCK * BLOCK < switch {
            120.0
        } else {
            150.0
        };
        let cycle = f64::from(SAMPLE_RATE) * 60.0 / bpm;
        let phase = beat.rem_euclid(1.0);
        let into_slice = (phase * 4.0).fract();
        if !(0.01..0.99).contains(&into_slice) {
            continue;
        }
        let delay = (phase * 4.0).floor() / 4.0 * cycle;
        let read = n as f64 - delay;
        let expected = read as f32 / RAMP_SCALE;
        assert!(
            (out - expected).abs() < RAMP_TOLERANCE * 4.0,
            "frame {n}: {out} vs {expected}"
        );
    }
}

#[test]
fn smoothing_keeps_corners_free_of_clicks() {
    // Not a divisor of the step lengths, so corners land away from zero crossings.
    let input = sine(233.0, 0.5, 4 * BEAT);
    let limit = max_step(&input) * 1.5;
    for (envelope, preset, id) in [
        (Envelope::Volume, "Gate 16", VOLUME_PRESET),
        (Envelope::Volume, "Chop A", VOLUME_PRESET),
        (Envelope::Time, "Stutter 4", TIME_PRESET),
        (Envelope::Time, "Skip 8", TIME_PRESET),
    ] {
        let mut smooth = Rig::new(&factory());
        smooth.set(TIME_LENGTH, QUARTER);
        smooth.set(VOLUME_LENGTH, QUARTER);
        smooth.set(id, slot(envelope, preset));
        let output = smooth.mono(&input);
        assert!(max_step(&output) < limit, "{preset}: {}", max_step(&output));

        let mut hard = hard_rig();
        hard.set(TIME_LENGTH, QUARTER);
        hard.set(VOLUME_LENGTH, QUARTER);
        hard.set(id, slot(envelope, preset));
        let output = hard.mono(&input);
        assert!(
            max_step(&output) > limit,
            "{preset} never clicks unsmoothed"
        );
    }
}

#[test]
fn every_preset_switched_live_stays_finite() {
    let mut rig = Rig::new(&factory());
    let input = noise(1.0, BEAT / 4, 11);
    for (id, envelope) in [
        (TIME_PRESET, Envelope::Time),
        (VOLUME_PRESET, Envelope::Volume),
    ] {
        for index in 0..preset_labels(envelope).len() {
            rig.change(id, index as f64);
            for length in 0..LENGTHS.len() {
                rig.change(TIME_LENGTH, length as f64);
                rig.change(VOLUME_LENGTH, length as f64);
                let [left, right] = rig.run(&input, &input);
                assert_finite(&left);
                assert_finite(&right);
                assert!(peak(&left) <= 1.0 + 1.0e-3, "{index}");
            }
        }
    }
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn renders_ten_seconds_well_inside_real_time() {
    let mut rig = Rig::new(&factory());
    rig.set(TIME_PRESET, slot(Envelope::Time, "Wobble Fast"));
    rig.set(VOLUME_PRESET, slot(Envelope::Volume, "Short 16"));
    let seconds = 10.0;
    let input = noise(0.5, (seconds * f64::from(SAMPLE_RATE)) as usize, 5);
    let started = Instant::now();
    let output = rig.mono(&input);
    let elapsed = started.elapsed().as_secs_f64();
    assert_finite(&output);
    // Debug builds are slow; even so the effect must run faster than real time.
    assert!(
        elapsed < seconds,
        "took {elapsed} s for {seconds} s of audio"
    );
}

/// A tempo that is not the fallback, so the gate must follow the host.
const GATE_TEMPO: f64 = 100.0;
/// Frames in one 1/16 step at `GATE_TEMPO`.
const SIXTEENTH: usize = 7_200;
/// Index of the 1/16T rate.
const SIXTEENTH_TRIPLET: f64 = 4.0;

/// A hard rig with the gate on.
fn gate_rig() -> Rig {
    let mut rig = hard_rig();
    rig.set(GATE, 1.0);
    rig
}

/// Renders a held level of 1 through `rig` at `GATE_TEMPO`.
fn gate_output(rig: &mut Rig, frames: usize) -> Vec<f32> {
    play_with_tempo_change(rig, &vec![1.0; frames], GATE_TEMPO, GATE_TEMPO, usize::MAX).0
}

#[test]
fn gate_steps_mute_and_pass_at_the_right_frames() {
    let mut rig = gate_rig();
    let output = gate_output(&mut rig, 17 * SIXTEENTH);
    // The default pattern opens every other step, so step 16 wraps to 0.
    for step in 0..17 {
        let start = step * SIXTEENTH;
        let expected = if step % 2 == 0 { 1.0 } else { 0.0 };
        for frame in [start + 2, start + SIXTEENTH / 2, start + SIXTEENTH - 2] {
            assert!(
                (output[frame] - expected).abs() < 1e-6,
                "step {step} frame {frame}: {}",
                output[frame]
            );
        }
    }
}

#[test]
fn gate_levels_depth_rate_and_swing_shape_the_steps() {
    let mut rig = gate_rig();
    rig.set(step_id(1, STEP_ON), 1.0);
    rig.set(step_id(1, STEP_LEVEL), 0.25);
    rig.set(GATE_DEPTH, 0.5);
    rig.set(GATE_STEPS, 4.0);
    let output = gate_output(&mut rig, 4 * SIXTEENTH);
    let middle = |step: usize| output[step * SIXTEENTH + SIXTEENTH / 2];
    // Open at full level, open at a quarter, then closed at half depth.
    for (step, expected) in [(0, 1.0), (1, 0.625), (2, 1.0), (3, 0.5)] {
        assert!((middle(step) - expected).abs() < 1e-6, "step {step}");
    }

    let mut triplets = gate_rig();
    triplets.set(GATE_RATE, SIXTEENTH_TRIPLET);
    let output = gate_output(&mut triplets, 4 * SIXTEENTH);
    let step = SIXTEENTH * 2 / 3;
    assert_eq!(output[step - 2], 1.0);
    assert_eq!(output[step + 2], 0.0);
    assert_eq!(output[2 * step + 2], 1.0);

    let mut swung = gate_rig();
    swung.set(GATE_SWING, 1.0);
    let output = gate_output(&mut swung, 2 * SIXTEENTH);
    // Full swing holds step 1 open for one and a half steps.
    let late = SIXTEENTH * 3 / 2;
    assert_eq!(output[late - 2], 1.0);
    assert_eq!(output[late + 2], 0.0);
}

#[test]
fn gate_edges_do_not_click_with_the_default_smoothing() {
    // 125 Hz puts the step edges on the sine peaks.
    let input = sine(125.0, 0.5, 4 * SIXTEENTH);
    let own = max_step(&input);
    let mut smooth = Rig::new(&factory());
    smooth.set(GATE, 1.0);
    let (output, _) =
        play_with_tempo_change(&mut smooth, &input, GATE_TEMPO, GATE_TEMPO, usize::MAX);
    assert_finite(&output);
    assert!(
        max_step(&output) < own * 2.5,
        "smoothed {} vs sine {own}",
        max_step(&output)
    );
    let mut hard = gate_rig();
    let (output, _) = play_with_tempo_change(&mut hard, &input, GATE_TEMPO, GATE_TEMPO, usize::MAX);
    assert!(max_step(&output) > own * 10.0, "a hard gate clicks");
}

#[test]
fn gate_off_by_default_and_old_ids_keep_their_names() {
    let mut rig = hard_rig();
    let input = sine(300.0, 0.5, 2 * SIXTEENTH);
    let (output, _) = play_with_tempo_change(&mut rig, &input, GATE_TEMPO, GATE_TEMPO, usize::MAX);
    assert_eq!(output, input);

    let instance = factory()
        .create(&crate::state::ProcessorState::default())
        .expect("shift builds");
    let name = |id: u32| {
        instance
            .controller
            .params()
            .iter()
            .find(|param| param.id.0 == id)
            .map(|param| param.name.to_string())
    };
    assert_eq!(name(71).as_deref(), Some("Volume 8 Tension"));
    assert_eq!(name(GATE).as_deref(), Some("Gate"));
    assert_eq!(name(step_id(0, STEP_ON)).as_deref(), Some("Step 1 On"));
    assert_eq!(
        name(step_id(31, STEP_LEVEL)).as_deref(),
        Some("Step 32 Level")
    );
}
