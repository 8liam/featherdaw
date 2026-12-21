use super::config::*;
use super::doubler::factory;
use crate::builtin::dynamics_kit::test_signals::*;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;

/// Pearson correlation of two equally long signals.
fn correlation(a: &[f32], b: &[f32]) -> f32 {
    let (mut ab, mut aa, mut bb) = (0.0_f64, 0.0_f64, 0.0_f64);
    for (x, y) in a.iter().zip(b) {
        let (x, y) = (f64::from(*x), f64::from(*y));
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    (ab / (aa * bb).sqrt().max(f64::MIN_POSITIVE)) as f32
}

fn doubled(params: &[(u32, f64)], input: &[f32]) -> [Vec<f32>; 2] {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    let output = rig.run(input, input);
    output.iter().for_each(|channel| assert_finite(channel));
    output
}

#[test]
fn the_doubles_are_decorrelated_left_and_right() {
    let input = noise(0.5, FRAMES, 7);
    for voices in 2..=MAX_VOICES {
        let [left, right] = doubled(&[(VOICES, voices as f64), (MIX, 1.0), (WIDTH, 1.0)], &input);
        let corr = correlation(&left[4_800..], &right[4_800..]);
        assert!(corr.abs() < 0.5, "{voices} voices: {corr}");
        assert!(rms(&left) > 0.05, "{voices} voices are quiet");
    }
}

#[test]
fn the_default_mix_widens_a_mono_voice() {
    let input = noise(0.5, FRAMES, 8);
    let [left, right] = doubled(&[], &input);
    let corr = correlation(&left, &right);
    assert!(corr < 0.95, "{corr}");
    assert!(corr > 0.0, "{corr}");
}

#[test]
fn zero_width_keeps_the_doubles_centred() {
    let input = noise(0.5, FRAMES, 9);
    let [left, right] = doubled(&[(WIDTH, 0.0), (MIX, 1.0)], &input);
    assert!(correlation(&left, &right) > 0.999);
}

#[test]
fn zero_mix_is_the_dry_signal_and_there_is_no_latency() {
    let input = noise(0.5, FRAMES, 10);
    let [left, right] = doubled(&[(MIX, 0.0)], &input);
    assert_eq!(left, input);
    assert_eq!(right, input);
    assert_eq!(Rig::new(&factory()).latency(), 0);
}

#[test]
fn the_low_cut_thins_the_doubles() {
    let input = sine(100.0, 0.5, FRAMES);
    let [cut, _] = doubled(&[(MIX, 1.0), (LOW_CUT, 800.0)], &input);
    let [open, _] = doubled(&[(MIX, 1.0), (LOW_CUT, LOW_CUT_RANGE.0)], &input);
    assert!(rms(&cut[4_800..]) < rms(&open[4_800..]) * 0.1);
}

#[test]
fn variation_bends_the_pitch_only_slightly() {
    let input = sine(440.0, 0.5, FRAMES);
    let [left, _] = doubled(&[(MIX, 1.0), (VARIATION, 1.0), (WIDTH, 0.0)], &input);
    let found = peak_frequency(&left[4_800..], 440.0, 100);
    let cents = 1_200.0 * (found / 440.0).log2();
    assert!(cents.abs() < 15.0, "{cents}");
}

#[test]
fn fits_the_cpu_budget() {
    let mut rig = Rig::new(&factory());
    rig.set(VOICES, MAX_VOICES as f64);
    assert_within_cpu_budget(&mut rig);
}

#[test]
fn ships_three_or_more_presets() {
    assert!(preset_count(&factory()) >= 3);
}
