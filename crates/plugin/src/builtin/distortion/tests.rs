use std::f32::consts::TAU;

use super::config::*;
use super::distortion::factory;
use crate::builtin::dsp::db_to_lin;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;

fn rig(kind: u32) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(SHAPE, f64::from(kind));
    rig.set(OVERSAMPLE, 0.0);
    rig
}

/// Power of one frequency in `samples` (Goertzel).
fn power_at(samples: &[f32], freq: f32) -> f32 {
    let omega = TAU * freq / SAMPLE_RATE as f32;
    let coeff = 2.0 * omega.cos();
    let (mut s1, mut s2) = (0.0_f32, 0.0_f32);
    for sample in samples {
        let s0 = sample + coeff * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    (s1 * s1 + s2 * s2 - coeff * s1 * s2) / samples.len() as f32
}

#[test]
fn the_off_shaper_and_zero_mix_pass_the_input() {
    let input = noise(0.5, 4_096, 1);
    let mut rig = rig(OFF);
    assert_eq!(rig.mono(&input), input);
    let mut rig = rig_with_mix();
    assert_eq!(rig.mono(&input), input);
}

fn rig_with_mix() -> Rig {
    let mut rig = rig(SOFT);
    rig.set(MIX, 0.0);
    rig
}

#[test]
fn soft_clip_stays_under_full_scale_and_adds_harmonics() {
    let mut rig = rig(SOFT);
    rig.set(DRIVE, 30.0);
    let input = sine(1_000.0, 0.9, SECOND);
    let output = rig.mono(&input);
    assert_finite(&output);
    assert!(peak(&output) <= 1.0);
    // A squashed sine carries energy at the third harmonic.
    assert!(power_at(&output[SECOND / 2..], 3_000.0) > 1.0e-3);
    assert!(power_at(&input[SECOND / 2..], 3_000.0) < 1.0e-6);
}

#[test]
fn hard_clip_flattens_the_peaks_at_full_scale() {
    let mut rig = rig(HARD);
    rig.set(DRIVE, 12.0);
    let output = rig.mono(&sine(997.0, 0.9, SECOND));
    assert!(peak(&output) <= 1.0);
    let flat = output.iter().filter(|s| s.abs() == 1.0).count();
    assert!(flat > SECOND / 5, "only {flat} clipped samples");
}

#[test]
fn tube_adds_even_harmonics_and_soft_clip_does_not() {
    let input = sine(500.0, 0.9, SECOND);
    let second_harmonic = |kind: u32| {
        let mut rig = rig(kind);
        rig.set(DRIVE, 10.0);
        let output = rig.mono(&input);
        assert_finite(&output);
        power_at(&output[SECOND / 2..], 1_000.0)
    };
    let tube = second_harmonic(TUBE);
    let soft = second_harmonic(SOFT);
    assert!(tube > 1.0e-3, "tube second harmonic {tube}");
    assert!(soft < tube * 0.01, "soft {soft}, tube {tube}");
}

#[test]
fn bit_crush_limits_the_number_of_levels() {
    let mut rig = rig(OFF);
    rig.set(BITS, 3.0);
    let output = rig.mono(&sine(97.0, 0.9, SECOND / 4));
    let mut levels: Vec<i32> = output.iter().map(|s| (s * 4.0).round() as i32).collect();
    levels.sort_unstable();
    levels.dedup();
    assert!(levels.len() <= 9, "{} levels", levels.len());
    assert!(
        output
            .iter()
            .all(|s| (s * 4.0 - (s * 4.0).round()).abs() < 1.0e-4)
    );
}

#[test]
fn downsampling_holds_each_sample() {
    let mut rig = rig(OFF);
    rig.set(DOWNSAMPLE, 4.0);
    let input = noise(0.5, 4_096, 9);
    let output = rig.mono(&input);
    for group in output.chunks(4) {
        assert!(group.iter().all(|s| *s == group[0]));
    }
    assert_eq!(output[0], input[0]);
    assert_eq!(output[4], input[4]);
}

#[test]
fn oversampling_cuts_aliasing() {
    // The fifth harmonic of 9 kHz is 45 kHz and folds down to 3 kHz.
    let input = sine(9_000.0, 0.9, SECOND);
    let mut plain = rig(HARD);
    plain.set(DRIVE, 20.0);
    let aliased = power_at(&plain.mono(&input)[SECOND / 2..], 3_000.0);
    let mut over = rig(HARD);
    over.set(DRIVE, 20.0);
    over.set(OVERSAMPLE, 1.0);
    let clean = power_at(&over.mono(&input)[SECOND / 2..], 3_000.0);
    assert!(
        clean < aliased * 0.25,
        "aliased {aliased}, oversampled {clean}"
    );
}

#[test]
fn the_tone_filter_darkens_the_output() {
    let mut bright = rig(HARD);
    bright.set(DRIVE, 20.0);
    let mut dark = rig(HARD);
    dark.set(DRIVE, 20.0);
    dark.set(TONE, 800.0);
    let input = noise(0.5, SECOND, 3);
    assert!(rms(&dark.mono(&input)) < rms(&bright.mono(&input)) * 0.5);
}

#[test]
fn every_shaper_stays_finite_with_oversampling_at_full_drive() {
    for kind in [SOFT, HARD, TUBE, THICKEN] {
        let mut rig = rig(kind);
        rig.set(OVERSAMPLE, 1.0);
        rig.set(DRIVE, 40.0);
        let output = rig.mono(&sweep(30.0, 20_000.0, 1.0, SECOND));
        assert_finite(&output);
        assert!(peak(&output) < 2.0);
    }
}

/// A decaying 55 Hz tone with a click on top, like a short bass hit.
fn bass_hit() -> Vec<f32> {
    let tone = sine(55.0, 0.6, SECOND);
    tone.iter()
        .enumerate()
        .map(|(n, s)| s * (-(n as f32) / (SECOND as f32 * 0.25)).exp())
        .collect()
}

#[test]
fn thicken_raises_loudness_under_a_bounded_peak() {
    let input = bass_hit();
    for drive in [0.0, 12.0, 24.0, 40.0] {
        let mut rig = rig(THICKEN);
        rig.set(DRIVE, drive);
        let output = rig.mono(&input);
        assert_finite(&output);
        assert!(peak(&output) < 1.0, "drive {drive}: peak {}", peak(&output));
        let louder = gain_db(&input, &output);
        assert!(louder > 1.0, "drive {drive}: {louder} dB");
        let crest_in = db(peak(&input)) - db(rms(&input));
        let crest_out = db(peak(&output)) - db(rms(&output));
        if drive >= 12.0 {
            assert!(
                crest_out < crest_in - 1.0,
                "drive {drive}: crest {crest_out} vs {crest_in}"
            );
        }
    }
}

#[test]
fn thicken_makeup_is_capped() {
    // A quiet tone sits under the threshold, so only the soft clip's
    // small-signal gain and the makeup reach it.
    let input = sine(110.0, 0.001, SECOND);
    for drive in [0.0, 24.0, 40.0] {
        let mut rig = rig(THICKEN);
        rig.set(DRIVE, drive);
        let output = rig.mono(&input);
        let gain = gain_db(&input[SECOND / 2..], &output[SECOND / 2..]);
        let small_signal = db_to_lin(drive as f32);
        let clip_gain = db(small_signal / small_signal.tanh());
        assert!(
            gain <= clip_gain + THICKEN_MAX_MAKEUP_DB + 0.1,
            "drive {drive}: {gain} dB"
        );
    }
}

#[test]
fn thicken_leaves_silence_clean() {
    let mut rig = rig(THICKEN);
    rig.set(DRIVE, 30.0);
    let mut input = bass_hit();
    input.extend(std::iter::repeat_n(0.0, SECOND * 3));
    let output = rig.mono(&input);
    assert!(output.iter().all(|s| *s == 0.0 || s.is_normal()));
    assert!(peak(&output[output.len() - SECOND..]) < 1.0e-6);
}
