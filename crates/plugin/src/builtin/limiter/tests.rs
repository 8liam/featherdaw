use super::config::*;
use super::limiter::factory;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;
const TAIL: usize = 24_000;

fn rig(ceiling: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(CEILING, ceiling);
    rig
}

#[test]
fn loud_noise_never_exceeds_the_ceiling() {
    let mut rig = rig(-1.0);
    let limit = 10.0_f32.powf(-1.0 / 20.0);
    let output = rig.mono(&noise(2.0, FRAMES, 3));
    assert_finite(&output);
    assert!(peak(&output) <= limit + 1.0e-6, "peak {}", peak(&output));
    assert!(peak(&output) > limit * 0.9, "limiter flattened the signal");
}

#[test]
fn a_loud_sweep_never_exceeds_the_ceiling_from_the_first_frame() {
    let mut rig = rig(-6.0);
    let limit = 10.0_f32.powf(-6.0 / 20.0);
    let output = rig.mono(&sweep(30.0, 18_000.0, 4.0, FRAMES));
    assert_finite(&output);
    assert!(peak(&output) <= limit + 1.0e-6);
}

#[test]
fn a_hot_sine_settles_on_the_ceiling() {
    let mut rig = rig(-1.0);
    let limit = 10.0_f32.powf(-1.0 / 20.0);
    let output = rig.mono(&sine(997.0, 1.5, FRAMES));
    let level = peak(&output[TAIL..]);
    assert!((level / limit - 1.0).abs() < 0.01, "level {level}");
}

#[test]
fn gain_pushes_a_quiet_signal_into_the_ceiling() {
    let mut rig = rig(-1.0);
    rig.set(GAIN, 12.0);
    let limit = 10.0_f32.powf(-1.0 / 20.0);
    let output = rig.mono(&sine(997.0, 0.25, FRAMES));
    let level = peak(&output[TAIL..]);
    assert!((level / limit - 1.0).abs() < 0.01, "level {level}");
}

#[test]
fn a_signal_under_the_ceiling_only_gets_delayed() {
    let mut rig = rig(-1.0);
    let latency = rig.latency() as usize;
    assert_eq!(latency, 144);
    let input = sine(440.0, 0.3, FRAMES);
    let output = rig.mono(&input);
    let drift = (TAIL..FRAMES)
        .map(|n| (output[n] - input[n - latency]).abs())
        .fold(0.0, f32::max);
    assert!(drift < 1.0e-4, "drift {drift}");
}

#[test]
fn the_gain_recovers_after_a_burst() {
    let mut rig = rig(-1.0);
    rig.set(RELEASE, 50.0);
    let mut input = noise(2.0, 4_800, 5);
    input.extend(sine(440.0, 0.3, FRAMES));
    let output = rig.mono(&input);
    let n = input.len();
    let quiet = &input[n - 4_800..];
    let out = &output[n - 4_800..];
    assert!(gain_db(quiet, out).abs() < 0.2);
}

#[test]
fn lookahead_changes_the_latency() {
    let mut rig = rig(-1.0);
    rig.set(LOOKAHEAD, 10.0);
    assert_eq!(rig.latency(), 480);
    let output = rig.mono(&noise(3.0, 8_000, 11));
    assert_finite(&output);
    assert!(peak(&output) <= 10.0_f32.powf(-1.0 / 20.0) + 1.0e-6);
}
