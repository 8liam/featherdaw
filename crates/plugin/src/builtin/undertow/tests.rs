use super::config::*;
use super::undertow::factory;
use crate::builtin::test_support::*;

const SECOND: usize = SAMPLE_RATE as usize;

fn rig(params: &[(u32, f64)]) -> Rig {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    rig
}

/// Everything on, hard.
const WORN: &[(u32, f64)] = &[
    (AGE, 1.0),
    (SUBMERGE, 0.6),
    (WOW, 1.0),
    (FLUTTER, 1.0),
    (SATURATION, 1.0),
    (HEAD_BUMP, 6.0),
    (HISS, 1.0),
    (CRACKLE, 1.0),
    (BITS, 6.0),
    (RATE, 6_000.0),
];

/// Checks that `output` is `input` late by `latency` frames.
fn assert_delayed(input: &[f32], output: &[f32], latency: usize) {
    assert!(output[..latency].iter().all(|sample| *sample == 0.0));
    for (frame, (want, got)) in input.iter().zip(&output[latency..]).enumerate() {
        assert!((want - got).abs() < 1.0e-6, "frame {frame}: {want} {got}");
    }
}

/// Level of `freq` in `output` against `reference`, in dB, past the settling.
fn tone_change_db(reference: &[f32], output: &[f32], freq: f64) -> f64 {
    let from = SECOND / 4;
    10.0 * (tone_power(&output[from..], freq) / tone_power(&reference[from..], freq)).log10()
}

#[test]
fn the_latency_is_the_base_delay() {
    assert_eq!(rig(&[]).latency(), 672, "14 ms at 48 kHz");
}

#[test]
fn defaults_pass_the_input_late_by_the_latency() {
    let mut rig = rig(&[]);
    let latency = rig.latency() as usize;
    let input = noise(0.5, SECOND / 2, 3);
    assert_delayed(&input, &rig.mono(&input), latency);
}

#[test]
fn zero_mix_is_the_dry_signal_even_when_worn() {
    let mut rig = rig(WORN);
    rig.set(MIX, 0.0);
    let latency = rig.latency() as usize;
    let input = noise(0.5, SECOND / 2, 4);
    let [left, right] = rig.run(&input, &input);
    assert_delayed(&input, &left, latency);
    assert_delayed(&input, &right, latency);
}

#[test]
fn submerge_takes_the_highs_away() {
    for freq in [1_500.0, 4_000.0] {
        let input = sine(freq, 0.5, SECOND);
        let open = rig(&[]).mono(&input);
        let under = rig(&[(SUBMERGE, 1.0)]).mono(&input);
        let change = tone_change_db(&open, &under, f64::from(freq));
        assert!(change < -35.0, "{freq} Hz: {change} dB");
    }
    let low = sine(120.0, 0.5, SECOND);
    let change = tone_change_db(
        &rig(&[]).mono(&low),
        &rig(&[(SUBMERGE, 1.0)]).mono(&low),
        120.0,
    );
    assert!(change > -9.0, "the low end stays: {change} dB");
}

#[test]
fn age_darkens_less_than_submerge() {
    let input = sine(10_000.0, 0.5, SECOND);
    let open = rig(&[]).mono(&input);
    let aged = tone_change_db(&open, &rig(&[(AGE, 1.0)]).mono(&input), 10_000.0);
    let under = tone_change_db(&open, &rig(&[(SUBMERGE, 1.0)]).mono(&input), 10_000.0);
    assert!(aged < -6.0, "{aged}");
    assert!(under < aged - 30.0, "{under} {aged}");
}

/// Spread in cents of the pitch of a 1 kHz tone measured in 100 ms windows.
fn pitch_spread(params: &[(u32, f64)]) -> f64 {
    let input = sine(1_000.0, 0.5, SECOND * 2);
    let output = rig(params).mono(&input);
    let window = SECOND / 10;
    let pitches: Vec<f64> = output[SECOND / 10..]
        .chunks_exact(window)
        .map(|chunk| peak_frequency(chunk, 1_000.0, 60))
        .collect();
    let high = pitches.iter().copied().fold(f64::MIN, f64::max);
    let low = pitches.iter().copied().fold(f64::MAX, f64::min);
    1_200.0 * (high / low).log2()
}

#[test]
fn wow_bends_the_pitch() {
    let still = pitch_spread(&[]);
    let wobbly = pitch_spread(&[(WOW, 1.0), (WOW_RATE, 1.0)]);
    assert!(still < 1.0, "still {still} cents");
    assert!(wobbly > 10.0, "wow {wobbly} cents");
}

#[test]
fn submerge_adds_wobble_too() {
    assert!(pitch_spread(&[(SUBMERGE, 0.5)]) > 3.0);
}

#[test]
fn renders_repeat_exactly() {
    let input = noise(0.3, SECOND, 9);
    let first = rig(WORN).run(&input, &input);
    let second = rig(WORN).run(&input, &input);
    assert_eq!(first, second, "two instances");
    let mut again = rig(WORN);
    again.run(&input, &input);
    again.reset();
    assert_eq!(again.run(&input, &input), first, "after a reset");
}

#[test]
fn silence_stays_finite_and_age_adds_noise() {
    let silence = vec![0.0; SECOND];
    let [left, right] = rig(WORN).run(&silence, &silence);
    assert_finite(&left);
    assert_finite(&right);
    assert!(rms(&left) > 1.0e-4, "hiss and crackle");
    assert_ne!(left, right, "the hiss differs per channel");
    let quiet = rig(&[(SUBMERGE, 1.0), (WOW, 1.0)]).mono(&silence);
    assert!(quiet.iter().all(|sample| *sample == 0.0));
}

#[test]
fn crush_holds_and_quantizes() {
    let input = noise(0.5, SECOND / 2, 6);
    let output = rig(&[(BITS, 4.0), (RATE, 4_000.0)]).mono(&input);
    let changes = output.windows(2).filter(|pair| pair[0] != pair[1]).count();
    assert!(changes <= 2_100, "about 4 000 takes a second: {changes}");
    for sample in &output {
        let steps = sample * 8.0;
        assert!((steps - steps.round()).abs() < 1.0e-4, "{sample}");
    }
}

/// Largest step between two frames.
fn largest_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .map(|pair| (pair[1] - pair[0]).abs())
        .fold(0.0_f32, f32::max)
}

#[test]
fn a_submerge_jump_glides_without_a_click() {
    let mut rig = rig(&[]);
    let input = sine(220.0, 0.5, SECOND);
    let mut output = rig.mono(&input[..SECOND / 2]);
    rig.change(SUBMERGE, 1.0);
    output.extend(rig.mono(&input[SECOND / 2..]));
    assert_finite(&output);
    let settled = largest_step(&output[SECOND * 3 / 4..]);
    let sweep = largest_step(&output);
    assert!(sweep < settled * 2.0, "{sweep} against {settled}");
}
