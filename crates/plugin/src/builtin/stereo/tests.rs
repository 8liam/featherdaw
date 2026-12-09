use super::config::*;
use super::stereo::factory;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;

fn rig() -> Rig {
    Rig::new(&factory())
}

#[test]
fn defaults_pass_the_signal_unchanged() {
    let mut rig = rig();
    let left = noise(0.5, 4_096, 1);
    let right = noise(0.5, 4_096, 2);
    let [out_left, out_right] = rig.run(&left, &right);
    assert_eq!(out_left, left);
    assert_eq!(out_right, right);
}

#[test]
fn zero_width_sums_to_mono_and_double_width_widens() {
    let mut rig = rig();
    let left = noise(0.5, 4_096, 1);
    let right = noise(0.5, 4_096, 2);
    rig.set(WIDTH, 0.0);
    let [out_left, out_right] = rig.run(&left, &right);
    assert_eq!(out_left, out_right);
    rig.set(WIDTH, 2.0);
    let [wide_left, wide_right] = rig.run(&left, &right);
    let side = |l: &[f32], r: &[f32]| {
        let diff: Vec<f32> = l.iter().zip(r).map(|(l, r)| (l - r) * 0.5).collect();
        rms(&diff)
    };
    let ratio = side(&wide_left, &wide_right) / side(&left, &right);
    assert!((ratio - 2.0).abs() < 1.0e-3, "side ratio {ratio}");
}

#[test]
fn pan_moves_the_image() {
    let mut rig = rig();
    let input = noise(0.5, 4_096, 3);
    rig.set(PAN, 1.0);
    let [left, right] = rig.run(&input, &input);
    assert!(peak(&left) == 0.0);
    assert_eq!(right, input);
    rig.set(PAN, -0.5);
    let [left, right] = rig.run(&input, &input);
    assert_eq!(left, input);
    assert!((rms(&right) / rms(&input) - 0.5).abs() < 1.0e-3);
}

#[test]
fn polarity_flips_the_chosen_side() {
    let mut rig = rig();
    let input = noise(0.5, 1_024, 4);
    rig.set(INVERT_LEFT, 1.0);
    let [left, right] = rig.run(&input, &input);
    assert!(left.iter().zip(&input).all(|(out, dry)| *out == -dry));
    assert_eq!(right, input);
}

#[test]
fn bass_below_the_frequency_goes_mono() {
    let mut rig = rig();
    rig.set(MONO_BELOW, 500.0);
    let low = sine(20.0, 0.5, SECOND);
    let inverted: Vec<f32> = low.iter().map(|s| -s).collect();
    let [left, _] = rig.run(&low, &inverted);
    assert_finite(&left);
    let cut = gain_db(&low[SECOND / 2..], &left[SECOND / 2..]);
    assert!(cut < -18.0, "side bass left at {cut} dB");
    // Highs keep their width.
    let high = sine(8_000.0, 0.5, SECOND);
    let inverted: Vec<f32> = high.iter().map(|s| -s).collect();
    let [left, _] = rig.run(&high, &inverted);
    assert!(gain_db(&high[SECOND / 2..], &left[SECOND / 2..]).abs() < 0.5);
}

#[test]
fn output_gain_applies() {
    let mut rig = rig();
    rig.set(OUTPUT, -6.0);
    let input = noise(0.5, 4_096, 5);
    let output = rig.mono(&input);
    assert!((gain_db(&input, &output) + 6.0).abs() < 0.01);
}
