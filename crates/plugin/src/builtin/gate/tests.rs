use super::config::*;
use super::gate::factory;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;

fn rig() -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(THRESHOLD, -40.0);
    rig.set(RANGE, -40.0);
    rig.set(RELEASE, 20.0);
    rig
}

#[test]
fn a_loud_signal_passes_at_unity() {
    let mut rig = rig();
    let input = sine(440.0, 0.5, FRAMES);
    let output = rig.mono(&input);
    assert_finite(&output);
    assert!(gain_db(&input[4_800..], &output[4_800..]).abs() < 0.1);
}

#[test]
fn a_quiet_signal_is_cut_by_the_range() {
    let mut rig = rig();
    let input = sine(440.0, 0.002, FRAMES);
    let output = rig.mono(&input);
    let cut = gain_db(&input[24_000..], &output[24_000..]);
    assert!((cut + 40.0).abs() < 1.0, "cut {cut} dB");
}

#[test]
fn hold_keeps_the_gate_open_after_the_signal_drops() {
    let mut rig = rig();
    rig.set(HOLD, 200.0);
    let mut input = sine(440.0, 0.5, 9_600);
    input.extend(sine(440.0, 0.0005, FRAMES));
    let output = rig.mono(&input);
    let held = 9_600 + 1_920..9_600 + 4_800;
    let early = gain_db(&input[held.clone()], &output[held]);
    assert!(early > -1.0, "held gain {early} dB");
    let late = 9_600 + 24_000..9_600 + 36_000;
    assert!(gain_db(&input[late.clone()], &output[late]) < -35.0);
}

#[test]
fn hysteresis_keeps_a_wobbling_signal_open() {
    let mut rig = rig();
    rig.set(HOLD, 0.0);
    rig.set(HYSTERESIS, 12.0);
    // Opens at -30 dBFS, then sits at -45 dBFS: inside the 12 dB band below
    // the -40 dB threshold only when hysteresis reaches -52.
    let mut input = sine(440.0, 0.03, 4_800);
    input.extend(sine(440.0, 0.0056, FRAMES));
    let output = rig.mono(&input);
    let tail = 24_000..FRAMES;
    assert!(gain_db(&input[tail.clone()], &output[tail]) > -1.0);
}

#[test]
fn lookahead_delays_the_signal_and_reports_it() {
    let mut rig = rig();
    rig.set(LOOKAHEAD, 2.0);
    assert_eq!(rig.latency(), 96);
    let output = rig.mono(&noise(0.5, 8_000, 9));
    assert_finite(&output);
}

#[test]
fn an_external_key_opens_the_gate_on_a_quiet_signal() {
    let mut rig = rig();
    rig.set(SIDECHAIN, SIDECHAIN_EXTERNAL as f64);
    let input = sine(440.0, 0.002, FRAMES);
    let key = sine(60.0, 0.5, FRAMES);
    let output = rig.mono_keyed(&input, &key);
    let open = gain_db(&input[24_000..], &output[24_000..]);
    assert!(open.abs() < 0.5, "keyed gain {open} dB");
    // The same quiet signal stays cut when the gate listens to itself.
    rig.reset();
    rig.set(SIDECHAIN, 0.0);
    let output = rig.mono_keyed(&input, &key);
    assert!(gain_db(&input[24_000..], &output[24_000..]) < -35.0);
}
