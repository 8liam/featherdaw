use super::config::*;
use super::trisquash::{band_id, factory};
use crate::builtin::dynamics_kit::test_signals::*;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;
const SETTLE: usize = 24_000;
/// Test frequencies inside each band at the default crossovers.
const LOW_HZ: f32 = 50.0;
const MID_HZ: f32 = 600.0;
const HIGH_HZ: f32 = 6_000.0;

/// A prepared Tri-Squash at `depth`, everything else at its default.
fn rig(depth: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(DEPTH, depth);
    rig
}

#[test]
fn depth_zero_nulls_against_the_dry_band_sum() {
    let mut squashed = rig(0.0);
    let mut dry = rig(1.0);
    dry.set(MIX, 0.0);
    for band in 0..BANDS {
        // Settings that would move a lot at any Depth above 0.
        squashed.set(band_id(band, BAND_DOWN_RATIO), 40.0);
        squashed.set(band_id(band, BAND_UP_RATIO), 40.0);
        squashed.set(band_id(band, BAND_GAIN), 12.0);
    }
    for input in [noise(0.8, FRAMES, 7), sweep(20.0, 20_000.0, 0.5, FRAMES)] {
        squashed.reset();
        dry.reset();
        let a = squashed.mono(&input);
        let b = dry.mono(&input);
        assert_finite(&a);
        assert_eq!(a, b);
    }
}

#[test]
fn depth_zero_is_flat_against_the_input() {
    let mut rig = rig(0.0);
    for freq in [30.0, LOW_HZ, 88.0, MID_HZ, 2_500.0, HIGH_HZ, 16_000.0] {
        for amp in [0.001, 0.5] {
            rig.reset();
            let input = sine(freq, amp, FRAMES);
            let output = rig.mono(&input);
            let change = gain_db(&input[SETTLE..], &output[SETTLE..]);
            assert!(change.abs() < 0.05, "{freq} Hz at {amp}: {change} dB");
        }
    }
}

#[test]
fn bands_sum_flat_at_neutral_settings() {
    let mut rig = rig(1.0);
    for band in 0..BANDS {
        rig.set(band_id(band, BAND_DOWN_RATIO), 1.0);
        rig.set(band_id(band, BAND_UP_RATIO), 1.0);
    }
    for freq in [30.0, LOW_HZ, 88.0, MID_HZ, 2_500.0, HIGH_HZ, 16_000.0] {
        for amp in [0.001, 0.5] {
            rig.reset();
            let input = sine(freq, amp, FRAMES);
            let output = rig.mono(&input);
            assert_finite(&output);
            let change = gain_db(&input[SETTLE..], &output[SETTLE..]);
            assert!(change.abs() < 0.05, "{freq} Hz at {amp}: {change} dB");
        }
    }
}

#[test]
fn quiet_signal_is_raised_in_every_band() {
    let mut rig = rig(1.0);
    for freq in [LOW_HZ, MID_HZ, HIGH_HZ] {
        rig.reset();
        // About -43 dB RMS: under the -36 dB up threshold, over the floor.
        let input = sine(freq, 0.01, FRAMES);
        let change = gain_db(&input[SETTLE..], &rig.mono(&input)[SETTLE..]);
        assert!(change > 3.0, "{freq} Hz raised only {change} dB");
    }
}

#[test]
fn loud_signal_is_reduced_in_every_band() {
    let mut rig = rig(1.0);
    for freq in [LOW_HZ, MID_HZ, HIGH_HZ] {
        rig.reset();
        // About -3 dB RMS: well over the -18 dB down threshold.
        let input = sine(freq, 1.0, FRAMES);
        let change = gain_db(&input[SETTLE..], &rig.mono(&input)[SETTLE..]);
        assert!(change < -6.0, "{freq} Hz cut only {change} dB");
    }
}

#[test]
fn depth_scales_the_squash() {
    let input = sine(MID_HZ, 1.0, FRAMES);
    let cut = |depth| gain_db(&input[SETTLE..], &rig(depth).mono(&input)[SETTLE..]);
    let (full, half) = (cut(1.0), cut(0.5));
    assert!(half < -3.0, "half {half} dB");
    assert!(
        (full - 2.0 * half).abs() < 0.5,
        "full {full} dB, half {half} dB"
    );
}

#[test]
fn silence_stays_silent_and_finite() {
    let mut rig = rig(1.0);
    for band in 0..BANDS {
        rig.set(band_id(band, BAND_UP_THRESHOLD), 0.0);
        rig.set(band_id(band, BAND_UP_RATIO), 40.0);
    }
    let output = rig.mono(&vec![0.0; FRAMES]);
    assert_finite(&output);
    assert_eq!(peak(&output), 0.0);
    // A noise floor far below the fade is not lifted.
    let hiss = noise(1.0e-5, FRAMES, 3);
    let change = gain_db(&hiss[SETTLE..], &rig.mono(&hiss)[SETTLE..]);
    assert!(change.abs() < 0.5, "hiss moved {change} dB");
}

#[test]
fn band_gain_and_output_lift_their_range() {
    let mut rig = rig(1.0);
    for band in 0..BANDS {
        rig.set(band_id(band, BAND_DOWN_RATIO), 1.0);
        rig.set(band_id(band, BAND_UP_RATIO), 1.0);
    }
    rig.set(band_id(2, BAND_GAIN), 6.0);
    let high = sine(10_000.0, 0.1, FRAMES);
    let lifted = gain_db(&high[SETTLE..], &rig.mono(&high)[SETTLE..]);
    assert!((lifted - 6.0).abs() < 0.1, "{lifted}");
    rig.reset();
    let low = sine(LOW_HZ, 0.1, FRAMES);
    let kept = gain_db(&low[SETTLE..], &rig.mono(&low)[SETTLE..]);
    assert!(kept.abs() < 0.1, "{kept}");
    rig.set(OUTPUT, -6.0);
    rig.reset();
    let lowered = gain_db(&low[SETTLE..], &rig.mono(&low)[SETTLE..]);
    assert!((lowered + 6.0).abs() < 0.1, "{lowered}");
}

#[test]
fn slower_time_lets_more_of_an_onset_through() {
    /// 10 to 30 ms after a loud tone starts.
    const ONSET: std::ops::Range<usize> = 480..1_440;
    let input = sine(MID_HZ, 1.0, FRAMES);
    let onset = |time| {
        let mut rig = rig(1.0);
        rig.set(TIME, time);
        gain_db(&input[ONSET], &rig.mono(&input)[ONSET])
    };
    let (fast, slow) = (onset(0.0), onset(1.0));
    assert!(slow > fast + 3.0, "slow {slow} dB, fast {fast} dB");
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn fits_the_cpu_budget() {
    let mut rig = rig(1.0);
    assert_within_cpu_budget(&mut rig);
}

#[test]
fn ships_two_to_four_presets() {
    assert!((2..=4).contains(&preset_count(&factory())));
}
