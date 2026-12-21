use super::config::*;
use super::multiband::{band_id, factory};
use crate::builtin::dynamics_kit::MAX_BANDS;
use crate::builtin::dynamics_kit::test_signals::*;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;
const SETTLE: usize = 12_000;

/// Every band left alone: threshold at 0 dB, ratio 1.
fn transparent(bands: usize) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(BANDS, bands as f64);
    rig.set(CEILING, 0.0);
    for band in 0..MAX_BANDS {
        rig.set(band_id(band, BAND_THRESHOLD), 0.0);
        rig.set(band_id(band, BAND_RATIO), 1.0);
    }
    rig
}

#[test]
fn bands_sum_flat_when_nothing_compresses() {
    for bands in 3..=MAX_BANDS {
        let mut rig = transparent(bands);
        for freq in [50.0, 150.0, 1_000.0, 2_500.0, 6_000.0, 12_000.0, 16_000.0] {
            rig.reset();
            let input = sine(freq, 0.25, FRAMES);
            let output = rig.mono(&input);
            assert_finite(&output);
            let change = gain_db(&input[SETTLE..], &output[SETTLE..]);
            assert!(
                change.abs() < 0.05,
                "{bands} bands at {freq} Hz: {change} dB"
            );
        }
    }
}

#[test]
fn reported_latency_matches_the_impulse() {
    let mut rig = transparent(3);
    let latency = rig.latency() as usize;
    // 2 ms band lookahead plus 1.5 ms limiter lookahead at 48 kHz.
    assert_eq!(latency, 96 + 72);
    let mut input = vec![0.0; 2_048];
    input[100] = 0.5;
    assert_impulse_latency(&rig.mono(&input), 100, latency);
    rig.set(LOOKAHEAD, 10.0);
    assert_eq!(rig.latency(), 480 + 72);
    rig.set(LOOKAHEAD, 0.0);
    assert_eq!(rig.latency(), 72);
}

#[test]
fn loud_input_never_passes_the_ceiling() {
    let mut rig = Rig::new(&factory());
    rig.set(CEILING, -1.0);
    rig.set(INPUT, 24.0);
    let limit = 10.0_f32.powf(-1.0 / 20.0);
    for input in [
        noise(1.0, FRAMES, 3),
        hits(1.0, FRAMES),
        sweep(30.0, 18_000.0, 1.0, FRAMES),
    ] {
        rig.reset();
        let output = rig.mono(&input);
        assert_finite(&output);
        assert!(peak(&output) <= limit, "peak {}", peak(&output));
        assert!(peak(&output) > limit * 0.9);
    }
}

#[test]
fn compression_narrows_the_gap_between_loud_and_quiet() {
    let mut rig = Rig::new(&factory());
    for band in 0..MAX_BANDS {
        rig.set(band_id(band, BAND_THRESHOLD), -30.0);
        rig.set(band_id(band, BAND_RATIO), 8.0);
        rig.set(band_id(band, BAND_ATTACK), 1.0);
        rig.set(band_id(band, BAND_RELEASE), 40.0);
    }
    let input = sections(0.5, FRAMES);
    let narrowed = contrast_db(&input) - contrast_db(&rig.mono(&input));
    assert!(narrowed > 10.0, "gap narrowed {narrowed} dB");
}

#[test]
fn a_limiting_band_only_touches_its_range() {
    let mut rig = transparent(3);
    rig.set(band_id(0, BAND_THRESHOLD), -20.0);
    rig.set(band_id(0, BAND_LIMIT), 1.0);
    let low = sine(60.0, 0.5, FRAMES);
    let high = sine(5_000.0, 0.5, FRAMES);
    let squashed = gain_db(&low[SETTLE..], &rig.mono(&low)[SETTLE..]);
    rig.reset();
    let kept = gain_db(&high[SETTLE..], &rig.mono(&high)[SETTLE..]);
    assert!(squashed < -10.0, "low band {squashed} dB");
    assert!(kept.abs() < 0.1, "high band {kept} dB");
}

#[test]
fn band_gain_lifts_one_band() {
    let mut rig = transparent(3);
    rig.set(band_id(2, BAND_GAIN), 6.0);
    let input = sine(10_000.0, 0.1, FRAMES);
    let change = gain_db(&input[SETTLE..], &rig.mono(&input)[SETTLE..]);
    assert!((change - 6.0).abs() < 0.1, "{change}");
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn five_bands_with_lookahead_fit_the_cpu_budget() {
    let mut rig = Rig::new(&factory());
    rig.set(BANDS, 5.0);
    rig.set(LOOKAHEAD, 10.0);
    assert_within_cpu_budget(&mut rig);
}

#[test]
fn ships_two_to_four_presets() {
    assert!((2..=4).contains(&preset_count(&factory())));
}
