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
fn fits_the_cpu_budget() {
    let mut rig = Rig::new(&factory());
    rig.set(ATTACK, 12.0);
    assert_within_cpu_budget(&mut rig);
}

#[test]
fn ships_two_to_four_presets() {
    assert!((2..=4).contains(&preset_count(&factory())));
}
