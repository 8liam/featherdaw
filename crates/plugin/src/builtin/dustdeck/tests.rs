use super::config::*;
use super::dustdeck::factory;
use crate::builtin::test_support::*;

const SECOND: usize = SAMPLE_RATE as usize;

fn rig(params: &[(u32, f64)]) -> Rig {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    rig
}

/// Everything on, hard, at the slowest tape.
const WORN: &[(u32, f64)] = &[
    (WEAR, 1.0),
    (TAPE_SPEED, 0.0),
    (WOW, 1.0),
    (FLUTTER, 1.0),
    (WOBBLE, 1.0),
    (SATURATION, 1.0),
    (HEAD_BUMP, 6.0),
    (HISS, 1.0),
    (CRACKLE, 1.0),
    (DENSITY, 200.0),
    (DUST, 1.0),
    (POPS, 1.0),
    (RUMBLE, 1.0),
];

/// Checks that `output` is `input` late by `latency` frames.
fn assert_delayed(input: &[f32], output: &[f32], latency: usize) {
    assert!(output[..latency].iter().all(|sample| *sample == 0.0));
    for (frame, (want, got)) in input.iter().zip(&output[latency..]).enumerate() {
        assert!((want - got).abs() < 1.0e-6, "frame {frame}: {want} {got}");
    }
}

#[test]
fn the_latency_is_the_base_delay() {
    assert_eq!(rig(&[]).latency(), 576, "12 ms at 48 kHz");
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
    let input = noise(0.5, SECOND / 2, 5);
    let [left, right] = rig.run(&input, &input);
    assert_delayed(&input, &left, latency);
    assert_delayed(&input, &right, latency);
}

#[test]
fn worn_renders_stay_finite_and_bounded() {
    for speed in 0..TAPE_SPEED_LABELS.len() {
        let mut params = WORN.to_vec();
        params.push((TAPE_SPEED, speed as f64));
        let input = noise(0.8, SECOND * 2, 11);
        let [left, right] = rig(&params).run(&input, &input);
        assert_finite(&left);
        assert_finite(&right);
        assert!(peak(&left) < 4.0, "speed {speed} peak {}", peak(&left));
    }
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
fn wear_adds_wow_on_its_own() {
    assert!(pitch_spread(&[(WEAR, 1.0)]) > 3.0);
}

#[test]
fn stereo_wobble_pulls_the_channels_apart() {
    let input = sine(1_000.0, 0.5, SECOND);
    let wow = [(WOW, 1.0), (WOW_RATE, 2.0)];
    let [left, right] = rig(&wow).run(&input, &input);
    let difference: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l - r).collect();
    assert!(peak(&difference) < 1.0e-6, "locked {}", peak(&difference));
    let mut wobbled = wow.to_vec();
    wobbled.push((WOBBLE, 1.0));
    let [left, right] = rig(&wobbled).run(&input, &input);
    let difference: Vec<f32> = left.iter().zip(&right).map(|(l, r)| l - r).collect();
    assert!(rms(&difference[SECOND / 4..]) > 0.01, "wobbled");
}

/// Level of a 12 kHz tone through the deck at `speed`, in dB.
fn highs_at(speed: f64) -> f32 {
    let input = sine(12_000.0, 0.5, SECOND);
    let output = rig(&[(TAPE_SPEED, speed)]).mono(&input);
    gain_db(
        &input[SECOND / 4..SECOND / 2],
        &output[SECOND / 4..SECOND / 2],
    )
}

#[test]
fn slower_tape_rolls_off_more_highs() {
    let levels: Vec<f32> = (0..TAPE_SPEED_LABELS.len())
        .map(|speed| highs_at(speed as f64))
        .collect();
    for pair in levels.windows(2) {
        assert!(pair[0] < pair[1] - 1.0, "{levels:?}");
    }
    assert!(levels[3].abs() < 0.1, "15 ips is open: {levels:?}");
}

#[test]
fn the_head_bump_follows_the_tape_speed() {
    let boost = |speed: f64, freq: f32| {
        let input = sine(freq, 0.1, SECOND);
        let output = rig(&[(TAPE_SPEED, speed), (HEAD_BUMP, 6.0)]).mono(&input);
        gain_db(
            &input[SECOND / 4..SECOND / 2],
            &output[SECOND / 4..SECOND / 2],
        )
    };
    assert!(boost(0.0, 50.0) > 5.0, "{}", boost(0.0, 50.0));
    assert!(boost(3.0, 100.0) > 5.0, "{}", boost(3.0, 100.0));
    assert!(boost(0.0, 50.0) > boost(3.0, 50.0));
}

/// RMS of the vinyl noise on silence with only crackle at `density`.
fn crackle_rms(density: f64) -> f32 {
    let silence = vec![0.0; SECOND * 2];
    rms(&rig(&[(CRACKLE, 1.0), (DENSITY, density)]).mono(&silence))
}

#[test]
fn crackle_density_scales_the_clicks() {
    let sparse = crackle_rms(2.0);
    let dense = crackle_rms(100.0);
    assert!(sparse > 0.0, "sparse crackle is silent");
    assert!(dense > sparse * 3.0, "sparse {sparse}, dense {dense}");
}

#[test]
fn every_vinyl_layer_makes_noise_on_silence() {
    let silence = vec![0.0; SECOND * 2];
    for id in [HISS, CRACKLE, DUST, POPS, RUMBLE] {
        let [left, right] = rig(&[(id, 1.0)]).run(&silence, &silence);
        assert_finite(&left);
        assert!(rms(&left) > 1.0e-4, "layer {id}: {}", rms(&left));
        assert!(rms(&right) > 1.0e-4, "layer {id}: {}", rms(&right));
    }
    let quiet = rig(&[(WOW, 1.0), (SATURATION, 1.0), (TAPE_SPEED, 0.0)]).mono(&silence);
    assert!(quiet.iter().all(|sample| *sample == 0.0));
}

#[test]
fn saturation_adds_harmonics() {
    let input = sine(500.0, 0.5, SECOND);
    let clean = rig(&[]).mono(&input);
    let driven = rig(&[(SATURATION, 1.0)]).mono(&input);
    let from = SECOND / 4;
    let third = |samples: &[f32]| tone_power(&samples[from..], 1_500.0);
    assert!(third(&driven) > third(&clean) * 100.0);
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
fn silence_after_a_burst_stays_clean() {
    let tape = [
        (WOW, 1.0),
        (FLUTTER, 1.0),
        (SATURATION, 1.0),
        (HEAD_BUMP, 6.0),
        (TAPE_SPEED, 0.0),
    ];
    let mut input = noise(0.8, SECOND / 4, 3);
    input.extend(std::iter::repeat_n(0.0, SECOND * 4));
    let [left, right] = rig(&tape).run(&input, &input);
    for sample in left.iter().chain(&right) {
        assert!(*sample == 0.0 || sample.is_normal(), "{sample}");
    }
    let tail = &left[left.len() - SECOND..];
    assert!(peak(tail) < 1.0e-6, "tail {}", peak(tail));
}
