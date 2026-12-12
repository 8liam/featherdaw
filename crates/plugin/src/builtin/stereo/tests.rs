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

#[test]
fn an_output_step_ramps_without_a_jump() {
    // Unsmoothed, a 0 to -24 dB step on a 0.5 DC input jumps by about 0.47.
    const MAX_JUMP: f32 = 0.005;
    let mut rig = rig();
    let input = vec![0.5; 2_048];
    let mut output = rig.mono(&input[..1_024]);
    rig.change(OUTPUT, OUTPUT_RANGE.0);
    output.extend(rig.mono(&input[1_024..]));
    let jump = output
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0, f32::max);
    assert!(jump < MAX_JUMP, "largest jump {jump}");
    let settled = 0.5 * 10.0_f32.powf(OUTPUT_RANGE.0 as f32 / 20.0);
    assert!((output[2_047] - settled).abs() < 1.0e-4);
}

fn side_rms(left: &[f32], right: &[f32]) -> f32 {
    let diff: Vec<f32> = left.iter().zip(right).map(|(l, r)| (l - r) * 0.5).collect();
    rms(&diff)
}

#[test]
fn zero_band_widths_give_mono() {
    let mut rig = rig();
    let left = noise(0.5, SECOND, 1);
    let right = noise(0.5, SECOND, 2);
    rig.set(LOW_WIDTH, 0.0);
    rig.set(HIGH_WIDTH, 0.0);
    let [out_left, out_right] = rig.run(&left, &right);
    assert_finite(&out_left);
    assert!(side_rms(&out_left, &out_right) < 1.0e-6);
}

#[test]
fn side_gain_scales_only_the_side() {
    let mut rig = rig();
    let left = noise(0.5, SECOND, 1);
    let right = noise(0.5, SECOND, 2);
    rig.set(SIDE_GAIN, -24.0);
    let [out_left, out_right] = rig.run(&left, &right);
    let mid = |l: &[f32], r: &[f32]| {
        let sum: Vec<f32> = l.iter().zip(r).map(|(l, r)| (l + r) * 0.5).collect();
        rms(&sum)
    };
    let side_drop = db(side_rms(&out_left, &out_right)) - db(side_rms(&left, &right));
    assert!((side_drop + 24.0).abs() < 0.5, "{side_drop}");
    assert!((mid(&out_left, &out_right) - mid(&left, &right)).abs() < 1.0e-3);
}

#[test]
fn band_widths_act_on_their_own_side_of_the_split() {
    let mut rig = rig();
    rig.set(LOW_WIDTH, 0.0);
    rig.set(WIDTH_SPLIT, 500.0);
    // A wide low tone collapses; a wide high tone stays wide.
    let low = sine(80.0, 0.5, SECOND);
    let high = sine(6_000.0, 0.5, SECOND);
    let invert = |signal: &[f32]| signal.iter().map(|s| -s).collect::<Vec<f32>>();
    let [low_left, low_right] = rig.run(&low, &invert(&low));
    rig.reset();
    let [high_left, high_right] = rig.run(&high, &invert(&high));
    let settle = SECOND / 4;
    assert!(side_rms(&low_left[settle..], &low_right[settle..]) < 0.05);
    assert!(side_rms(&high_left[settle..], &high_right[settle..]) > 0.3);
}

#[test]
fn haas_delay_moves_one_side_later() {
    let mut rig = rig();
    rig.set(HAAS, 10.0);
    let input = impulse(0, 2_048);
    let [left, right] = rig.run(&input, &input);
    // 10 ms at 48 kHz.
    assert_eq!(left[0], 1.0);
    assert_eq!(right[480], 1.0);
    assert_eq!(right[0], 0.0);
    rig.set(HAAS, -10.0);
    let [left, right] = rig.run(&input, &input);
    assert_eq!(right[0], 1.0);
    assert_eq!(left[480], 1.0);
}

#[test]
fn the_pan_lfo_swings_the_image() {
    let mut rig = rig();
    rig.set(PAN_LFO_DEPTH, 1.0);
    rig.set(PAN_LFO_RATE, 2.0);
    let input = vec![0.5; SECOND];
    let [left, right] = rig.run(&input, &input);
    // Over one second at 2 Hz the image reaches both sides.
    assert!(left.iter().any(|s| *s < 0.05));
    assert!(right.iter().any(|s| *s < 0.05));
    assert!(left.iter().zip(&right).all(|(l, r)| l.max(*r) >= 0.499));
}

#[test]
fn a_synced_pan_lfo_follows_the_tempo() {
    let mut rig = rig();
    rig.set(PAN_LFO_DEPTH, 1.0);
    // "1/4" at 120 bpm: one swing every 0.5 s.
    let quarter = crate::builtin::dsp::NOTE_LABELS
        .iter()
        .position(|label| *label == "1/4")
        .unwrap_or(0);
    rig.set(PAN_LFO_SYNC, quarter as f64);
    rig.transport.tempo = 120.0;
    let input = vec![0.5; SECOND];
    let [left, _] = rig.run(&input, &input);
    // Left is quietest when the pan peaks right: a quarter of each cycle.
    let quietest = |range: std::ops::Range<usize>| {
        range
            .min_by(|a, b| left[*a].total_cmp(&left[*b]))
            .unwrap_or(0)
    };
    let first = quietest(0..SECOND / 2);
    let second = quietest(SECOND / 2..SECOND);
    assert!(
        (second - first).abs_diff(SECOND / 2) <= 2,
        "{first} {second}"
    );
}
