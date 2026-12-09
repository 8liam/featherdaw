use super::config::*;
use super::phaser::factory;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;

fn rig(stages: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(DEPTH, 0.0);
    rig.set(FEEDBACK, 0.0);
    rig.set(CENTRE, 1_000.0);
    rig.set(MIX, 0.5);
    rig.set(STAGES, stages);
    rig
}

#[test]
fn two_stages_cancel_the_centre_frequency() {
    // Two first-order all-passes turn the phase by 180 degrees at the centre.
    let mut rig = rig(0.0);
    let input = sine(1_000.0, 0.5, SECOND);
    let output = rig.mono(&input);
    assert_finite(&output);
    let level = gain_db(&input[9_600..], &output[9_600..]);
    assert!(level < -40.0, "notch depth {level} dB");
    // Far from the centre the stages are nearly in phase with the dry signal.
    let input = sine(40.0, 0.5, SECOND);
    let output = rig.mono(&input);
    assert!(gain_db(&input[9_600..], &output[9_600..]) > -1.0);
}

#[test]
fn four_stages_keep_the_centre_at_full_level() {
    let mut rig = rig(1.0);
    let input = sine(1_000.0, 0.5, SECOND);
    let output = rig.mono(&input);
    assert!(gain_db(&input[9_600..], &output[9_600..]).abs() < 0.1);
}

#[test]
fn zero_mix_is_the_dry_signal() {
    let mut rig = rig(1.0);
    rig.set(MIX, 0.0);
    let input = noise(0.5, 4_096, 22);
    assert_eq!(rig.mono(&input), input);
}

#[test]
fn a_swept_phaser_with_feedback_stays_finite() {
    for stages in 0..5 {
        let mut rig = rig(f64::from(stages));
        rig.set(DEPTH, 1.0);
        rig.set(RATE, 10.0);
        rig.set(FEEDBACK, 0.9);
        let output = rig.mono(&noise(0.5, SECOND, 3));
        assert_finite(&output);
        assert!(peak(&output) < 50.0);
        rig.set(FEEDBACK, -0.9);
        assert_finite(&rig.mono(&sweep(30.0, 18_000.0, 0.5, SECOND)));
    }
}
