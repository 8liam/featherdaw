use super::config::*;
use super::transient::factory;
use crate::builtin::dynamics_kit::test_signals::*;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;
/// Frames between hits in `hits`, and how far into each the tail starts.
const HIT_SPACING: usize = 6_000;
const TAIL_START: usize = 2_400;

fn shaped(attack: f64, sustain: f64, input: &[f32]) -> Vec<f32> {
    let mut rig = Rig::new(&factory());
    rig.set(ATTACK, attack);
    rig.set(SUSTAIN, sustain);
    let output = rig.mono(input);
    assert_finite(&output);
    output
}

/// RMS of the decaying part of every hit.
fn tail_rms(samples: &[f32]) -> f32 {
    let tails: Vec<f32> = samples
        .chunks(HIT_SPACING)
        .flat_map(|hit| hit[TAIL_START..].iter().copied())
        .collect();
    rms(&tails)
}

#[test]
fn neutral_settings_change_nothing_and_add_no_latency() {
    let input = hits(0.5, FRAMES);
    let output = shaped(0.0, 0.0, &input);
    assert_eq!(output, input);
    assert_eq!(Rig::new(&factory()).latency(), 0);
}

#[test]
fn attack_gain_raises_and_lowers_the_crest_factor() {
    let input = hits(0.25, FRAMES);
    let crest = crest_db(&input);
    let punchy = crest_db(&shaped(12.0, 0.0, &input));
    let soft = crest_db(&shaped(-12.0, 0.0, &input));
    assert!(punchy > crest + 2.0, "{punchy} vs {crest}");
    assert!(soft < crest - 2.0, "{soft} vs {crest}");
}

#[test]
fn sustain_gain_moves_the_tails() {
    let input = hits(0.25, FRAMES);
    let tail = db(tail_rms(&input));
    let long = db(tail_rms(&shaped(0.0, 12.0, &input)));
    let short = db(tail_rms(&shaped(0.0, -12.0, &input)));
    assert!(long > tail + 3.0, "{long} vs {tail}");
    assert!(short < tail - 3.0, "{short} vs {tail}");
}

#[test]
fn a_steady_tone_is_left_alone() {
    let input = sine(440.0, 0.5, FRAMES);
    let output = shaped(12.0, 12.0, &input);
    let change = gain_db(&input[FRAMES / 2..], &output[FRAMES / 2..]);
    assert!(change.abs() < 0.5, "{change}");
}

#[test]
fn silence_stays_silent() {
    let output = shaped(24.0, 24.0, &vec![0.0; FRAMES]);
    assert!(output.iter().all(|s| *s == 0.0));
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn fits_the_cpu_budget() {
    let mut rig = Rig::new(&factory());
    rig.set(ATTACK, 12.0);
    assert_within_cpu_budget(&mut rig);
}

#[test]
fn ships_two_to_four_presets() {
    assert!((2..=4).contains(&preset_count(&factory())));
}

/// `samples` through a 4th-order high-pass at `freq`.
fn high_passed(samples: &[f32], freq: f64) -> Vec<f32> {
    use crate::builtin::dsp::{Biquad, Coeffs};
    let mut stages = [Biquad::new(), Biquad::new()];
    let coeffs = Coeffs::high_pass(
        freq,
        std::f64::consts::FRAC_1_SQRT_2,
        f64::from(SAMPLE_RATE),
    );
    stages.iter_mut().for_each(|stage| stage.set(coeffs));
    samples
        .iter()
        .map(|sample| stages.iter_mut().fold(*sample, |s, stage| stage.process(s)))
        .collect()
}

#[test]
fn a_low_band_split_leaves_the_highs_untouched() {
    let tone = sine(8_000.0, 0.1, FRAMES);
    let input: Vec<f32> = hits(0.25, FRAMES)
        .iter()
        .zip(&tone)
        .map(|(hit, tone)| hit + tone)
        .collect();
    let mut rig = Rig::new(&factory());
    rig.set(ATTACK, 12.0);
    rig.set(BAND, BAND_LOW as f64);
    rig.set(SPLIT, 1_000.0);
    let output = rig.mono(&input);
    assert_finite(&output);
    let change: Vec<f32> = output.iter().zip(&input).map(|(o, i)| o - i).collect();
    // The low hits were shaped...
    assert!(rms(&change) > 0.01, "{}", rms(&change));
    // ...but nothing changed up at the tone.
    let high_change = rms(&high_passed(&change, 4_000.0)[1_000..]);
    assert!(high_change < rms(&tone) * 0.01, "{high_change}");
}

#[test]
fn a_high_band_split_ignores_low_hits() {
    let input = hits(0.25, FRAMES);
    let mut rig = Rig::new(&factory());
    rig.set(ATTACK, 12.0);
    rig.set(SUSTAIN, -12.0);
    rig.set(BAND, BAND_HIGH as f64);
    rig.set(SPLIT, 8_000.0);
    let output = rig.mono(&input);
    let full = shaped(12.0, -12.0, &input);
    let change = |out: &[f32]| {
        let diff: Vec<f32> = out.iter().zip(&input).map(|(o, i)| o - i).collect();
        rms(&diff)
    };
    assert!(change(&output) < change(&full) * 0.1);
}

#[test]
fn drive_saturates_loud_peaks() {
    let input = hits(0.9, FRAMES);
    let mut rig = Rig::new(&factory());
    rig.set(DRIVE, 18.0);
    let output = rig.mono(&input);
    assert_finite(&output);
    assert!(peak(&output) < peak(&input) * 0.6, "{}", peak(&output));
}
