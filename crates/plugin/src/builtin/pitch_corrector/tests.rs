use super::config::*;
use super::pitch_corrector::factory;
use crate::builtin::dsp::PitchDetector;
use crate::builtin::test_support::*;

const SECOND: usize = SAMPLE_RATE as usize;
/// Scale indices in `SCALES`.
const CHROMATIC: f64 = 0.0;
const MAJOR: f64 = 1.0;
/// Key index of C.
const C: f64 = 0.0;
/// How close a corrected tone must land, in cents.
const TOLERANCE: f64 = 3.0;

/// `frequency` moved by `cents`.
fn detune(frequency: f64, cents: f64) -> f64 {
    frequency * 2.0_f64.powf(cents / 1_200.0)
}

/// The output of a fresh corrector set up by `params`, fed a sine.
fn corrected(params: &[(u32, f64)], frequency: f64, frames: usize) -> Vec<f32> {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    rig.mono(&sine(frequency as f32, 0.5, frames))
}

/// The median pitch a YIN detector hears in `samples`. Between the
/// shifter's crossfades the tone sits exactly on its pitch; the median
/// skips the short crossfades.
fn pitch_of(samples: &[f32]) -> f64 {
    let mut detector = PitchDetector::default();
    detector.allocate(f64::from(SAMPLE_RATE), DETECT_HOP);
    let mut found = Vec::new();
    for sample in samples {
        if detector.push(*sample)
            && let Some(pitch) = detector.latest()
        {
            found.push(pitch.frequency);
        }
    }
    assert!(!found.is_empty(), "no pitch heard");
    found.sort_by(f64::total_cmp);
    found[found.len() / 2]
}

/// Cents between `got` and `want`.
fn cents(got: f64, want: f64) -> f64 {
    1_200.0 * (got / want).log2()
}

#[test]
fn snaps_a_detuned_sine_to_the_nearest_note() {
    let input = detune(440.0, 30.0);
    for keep in [0.0, 1.0] {
        let output = corrected(
            &[(SCALE, CHROMATIC), (SPEED, 0.0), (KEEP_FORMANTS, keep)],
            input,
            SECOND,
        );
        let got = pitch_of(&output[SECOND / 2..]);
        assert!(
            cents(got, 440.0).abs() < TOLERANCE,
            "{got} Hz, formants {keep}"
        );
    }
}

#[test]
fn the_scale_picks_the_note() {
    // C#4 + 10 cents is nearer D4 than C4 and C# is not in C major.
    let input = detune(277.18, 10.0);
    let output = corrected(&[(KEY, C), (SCALE, MAJOR), (SPEED, 0.0)], input, SECOND);
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(cents(got, 293.66).abs() < TOLERANCE, "{got} Hz");
    // In D major (C# allowed) the same input lands on C#4.
    let output = corrected(&[(KEY, 2.0), (SCALE, MAJOR), (SPEED, 0.0)], input, SECOND);
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(cents(got, 277.18).abs() < TOLERANCE, "{got} Hz");
}

#[test]
fn slow_speed_takes_time_to_arrive() {
    let input = detune(440.0, 40.0);
    let output = corrected(&[(SPEED, 400.0), (KEEP_FORMANTS, 0.0)], input, SECOND * 2);
    let early = pitch_of(&output[..SECOND / 4]);
    let late = pitch_of(&output[SECOND * 3 / 2..]);
    assert!(cents(early, 440.0) > 15.0, "early {early} Hz");
    assert!(cents(late, 440.0).abs() < TOLERANCE, "late {late} Hz");
}

#[test]
fn zero_mix_passes_the_dry_signal_after_the_latency() {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 0.0);
    let latency = rig.latency() as usize;
    let input = sine(300.0, 0.5, SECOND / 2);
    let output = rig.mono(&input);
    for (want, got) in input.iter().zip(&output[latency..]) {
        assert!((want - got).abs() < 1.0e-6);
    }
}

#[test]
fn the_latency_follows_the_formant_switch() {
    let mut rig = Rig::new(&factory());
    let with = rig.latency();
    rig.change(KEEP_FORMANTS, 0.0);
    let without = rig.latency();
    assert_eq!(without as usize, SECOND * 40 / 1_000 / 2);
    assert!(with > without);
}

#[test]
fn live_changes_do_not_allocate_and_stay_finite() {
    let mut rig = Rig::new(&factory());
    let first = rig.mono(&sweep(100.0, 800.0, 0.5, SECOND / 2));
    rig.change(KEY, 7.0);
    rig.change(SCALE, 6.0);
    rig.change(HUMANIZE, 1.0);
    rig.change(KEEP_FORMANTS, 0.0);
    rig.change(SPEED, 0.0);
    let second = rig.mono(&sweep(800.0, 100.0, 0.5, SECOND / 2));
    assert_finite(&first);
    assert_finite(&second);
    assert!(peak(&second) < 1.5);
}
