use super::config::*;
use super::flanger::factory;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;

fn rig() -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(DEPTH, 0.0);
    rig.set(FEEDBACK, 0.0);
    rig.set(MIX, 0.5);
    rig
}

#[test]
fn a_half_period_delay_cancels_the_tone() {
    let mut rig = rig();
    // 1 ms is half a period of 500 Hz.
    rig.set(DELAY, 1.0);
    let input = sine(500.0, 0.5, SECOND);
    let output = rig.mono(&input);
    assert_finite(&output);
    let level = gain_db(&input[4_800..], &output[4_800..]);
    assert!(level < -40.0, "cancelled to {level} dB");
    // A whole period adds up instead: +6 dB at mix 0.5 against dry alone.
    let mut rig = self::rig();
    rig.set(DELAY, 2.0);
    let output = rig.mono(&input);
    assert!(gain_db(&input[4_800..], &output[4_800..]).abs() < 0.1);
}

#[test]
fn feedback_makes_the_echo_repeat() {
    let mut rig = rig();
    rig.set(DELAY, 1.0);
    rig.set(FEEDBACK, 0.5);
    rig.set(MIX, 1.0);
    let response = rig.mono(&impulse(0, 1_024));
    assert!((response[48] - 1.0).abs() < 1.0e-6);
    assert!((response[96] - 0.5).abs() < 1.0e-6);
    assert!((response[144] - 0.25).abs() < 1.0e-6);
}

#[test]
fn zero_mix_is_the_dry_signal() {
    let mut rig = rig();
    rig.set(MIX, 0.0);
    let input = noise(0.5, 4_096, 5);
    assert_eq!(rig.mono(&input), input);
}

#[test]
fn full_sweeps_and_feedback_stay_finite_and_bounded() {
    let mut rig = rig();
    rig.set(DEPTH, 1.0);
    rig.set(RATE, 5.0);
    rig.set(DELAY, 10.0);
    rig.set(FEEDBACK, 0.95);
    let output = rig.mono(&noise(0.5, 2 * SECOND, 17));
    assert_finite(&output);
    assert!(peak(&output) < 50.0);
    rig.set(FEEDBACK, -0.95);
    assert_finite(&rig.mono(&noise(0.5, SECOND, 18)));
}
