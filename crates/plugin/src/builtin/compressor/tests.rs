use super::compressor::factory;
use super::config::*;
use crate::builtin::test_support::*;

const FRAMES: usize = 24_000;
const TAIL: usize = 12_000;

fn rig() -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(KNEE, 0.0);
    rig.set(ATTACK, 0.1);
    rig
}

fn tail_peak_db(output: &[f32]) -> f32 {
    db(peak(&output[TAIL..]))
}

#[test]
fn a_loud_sine_is_reduced_by_the_ratio() {
    let mut rig = rig();
    rig.set(THRESHOLD, -20.0);
    rig.set(RATIO, 4.0);
    let output = rig.mono(&sine(1_000.0, 1.0, FRAMES));
    assert_finite(&output);
    // 20 dB over the threshold at 4:1 leaves 5 dB: -15 dBFS.
    let level = tail_peak_db(&output);
    assert!((level + 15.0).abs() < 0.3, "output {level} dBFS");
}

#[test]
fn a_quiet_sine_passes_untouched() {
    let mut rig = rig();
    rig.set(THRESHOLD, -20.0);
    let input = sine(1_000.0, 0.05, FRAMES);
    let output = rig.mono(&input);
    assert!(gain_db(&input[TAIL..], &output[TAIL..]).abs() < 0.05);
}

#[test]
fn the_knee_bends_the_curve_at_the_threshold() {
    let mut rig = rig();
    rig.set(THRESHOLD, -20.0);
    rig.set(RATIO, 4.0);
    rig.set(KNEE, 12.0);
    let output = rig.mono(&sine(1_000.0, 0.1, FRAMES));
    // At the threshold the soft knee takes (1/4 - 1) * 6^2 / 24 = 1.125 dB.
    let level = tail_peak_db(&output);
    assert!((level - (-20.0 - 1.125)).abs() < 0.3, "output {level} dBFS");
}

#[test]
fn makeup_gain_applies() {
    let mut rig = rig();
    rig.set(THRESHOLD, 0.0);
    rig.set(MAKEUP, 6.0);
    let input = sine(1_000.0, 0.1, FRAMES);
    let output = rig.mono(&input);
    assert!((gain_db(&input[TAIL..], &output[TAIL..]) - 6.0).abs() < 0.05);
}

#[test]
fn a_slow_attack_lets_the_transient_through() {
    let mut rig = rig();
    rig.set(THRESHOLD, -30.0);
    rig.set(RATIO, 10.0);
    rig.set(ATTACK, 50.0);
    let output = rig.mono(&sine(1_000.0, 1.0, FRAMES));
    assert!(peak(&output[..96]) > 3.0 * peak(&output[TAIL..]));
}

#[test]
fn lookahead_reports_and_applies_its_latency() {
    let mut rig = rig();
    assert_eq!(rig.latency(), 0);
    rig.set(LOOKAHEAD, 5.0);
    assert_eq!(rig.latency(), 240);
    rig.set(THRESHOLD, 0.0);
    let output = rig.mono(&impulse(10, 1_024));
    assert!((output[250] - 1.0).abs() < 1.0e-4);
    assert!(output[..250].iter().all(|sample| sample.abs() < 1.0e-6));
}

#[test]
fn noise_and_silence_stay_finite() {
    let mut rig = rig();
    rig.set(THRESHOLD, -60.0);
    rig.set(RATIO, 20.0);
    assert_finite(&rig.mono(&noise(1.0, FRAMES, 7)));
    assert_finite(&rig.mono(&vec![0.0; 1_024]));
}

#[test]
fn an_external_key_ducks_a_quiet_signal_and_declares_the_input() {
    let mut rig = rig();
    assert!(rig.processor.sidechain_input());
    rig.set(THRESHOLD, -20.0);
    rig.set(RATIO, 20.0);
    let pad = sine(220.0, 0.05, FRAMES);
    let kick = sine(60.0, 1.0, FRAMES);
    // Internal: the quiet pad stays under the threshold whatever the key does.
    let internal = rig.mono_keyed(&pad, &kick);
    assert!(gain_db(&pad[TAIL..], &internal[TAIL..]).abs() < 0.05);
    rig.reset();
    rig.set(SIDECHAIN, SIDECHAIN_EXTERNAL as f64);
    let ducked = rig.mono_keyed(&pad, &kick);
    let reduction = gain_db(&pad[TAIL..], &ducked[TAIL..]);
    // A 0 dBFS key is 20 dB over the threshold: 19 dB of reduction at 20:1.
    assert!(reduction < -15.0, "reduction {reduction} dB");
    // External with no key arriving detects silence and leaves the pad alone.
    rig.reset();
    let unkeyed = rig.mono(&pad);
    assert!(gain_db(&pad[TAIL..], &unkeyed[TAIL..]).abs() < 0.05);
}
