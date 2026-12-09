use super::chorus::factory;
use super::config::*;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;

fn rig() -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 1.0);
    rig
}

fn first_peak(samples: &[f32]) -> usize {
    samples
        .iter()
        .enumerate()
        .fold((0, 0.0), |best, (at, sample)| {
            if sample.abs() > best.1 {
                (at, sample.abs())
            } else {
                best
            }
        })
        .0
}

#[test]
fn without_depth_an_impulse_returns_after_the_delay() {
    let mut rig = rig();
    rig.set(DEPTH, 0.0);
    rig.set(DELAY, 10.0);
    let response = rig.mono(&impulse(0, 4_096));
    // 10 ms at 48 kHz is 480 frames.
    assert_eq!(first_peak(&response), 480);
    assert!((response[480] - 1.0).abs() < 1.0e-6);
}

#[test]
fn zero_mix_is_the_dry_signal() {
    let mut rig = rig();
    rig.set(MIX, 0.0);
    let input = noise(0.5, 4_096, 12);
    assert_eq!(rig.mono(&input), input);
}

#[test]
fn modulation_moves_the_echo_over_time() {
    let mut rig = rig();
    rig.set(DEPTH, 1.0);
    rig.set(RATE, 1.0);
    rig.set(DELAY, 15.0);
    let mut input = impulse(0, SECOND);
    input[SECOND / 4] = 1.0;
    let response = rig.mono(&input);
    let first = first_peak(&response[..SECOND / 8]);
    let second = first_peak(&response[SECOND / 4..SECOND / 4 + SECOND / 8]);
    assert_ne!(first, second, "echo did not move");
}

#[test]
fn the_right_channel_runs_out_of_phase_with_spread() {
    let mut rig = rig();
    rig.set(DEPTH, 1.0);
    rig.set(SPREAD, 1.0);
    let input = noise(0.5, SECOND, 4);
    let [left, right] = rig.run(&input, &input);
    assert_ne!(left, right);
    assert_finite(&left);
    assert_finite(&right);
}

#[test]
fn a_wet_signal_stays_close_to_the_input_level() {
    let mut rig = rig();
    let input = noise(0.5, SECOND, 21);
    let output = rig.mono(&input);
    // Two decorrelated voices averaged cost 3 dB of noise, and linear
    // interpolation takes about 2 dB more from white noise.
    let level = gain_db(&input[4_800..], &output[4_800..]);
    assert!((-6.0..0.5).contains(&level), "wet level {level} dB");
}
