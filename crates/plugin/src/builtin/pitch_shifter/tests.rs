use std::f32::consts::TAU;

use super::config::*;
use super::pitch_shifter::factory;
use crate::builtin::test_support::*;

const SECOND: usize = SAMPLE_RATE as usize;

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

fn shifted(semitones: f64, cents: f64, input: &[f32]) -> Vec<f32> {
    let mut rig = Rig::new(&factory());
    rig.set(PITCH, semitones);
    rig.set(FINE, cents);
    rig.mono(input)
}

#[test]
fn no_shift_passes_the_input_after_the_latency() {
    let mut rig = Rig::new(&factory());
    let latency = rig.latency() as usize;
    assert_eq!(latency, SECOND * 50 / 1_000 / 2);
    let input = noise(0.5, 8_000, 3);
    let output = rig.mono(&input);
    assert!(output[..latency].iter().all(|sample| *sample == 0.0));
    for (want, got) in input.iter().zip(&output[latency..]) {
        assert!((want - got).abs() < 1.0e-6);
    }
}

#[test]
fn the_latency_follows_the_window() {
    let mut rig = Rig::new(&factory());
    rig.change(WINDOW, 100.0);
    assert_eq!(rig.latency() as usize, SECOND / 10 / 2);
}

#[test]
fn octaves_move_a_tone_up_and_down() {
    let input = sine(440.0, 0.5, SECOND);
    for (semitones, target) in [(12.0, 880.0), (-12.0, 220.0), (7.0, 659.26)] {
        let output = shifted(semitones, 0.0, &input);
        let tail = &output[SECOND / 4..];
        let moved = power_at(tail, target);
        let left = power_at(tail, 440.0);
        assert!(moved > left * 20.0, "{semitones}: {moved} vs {left}");
    }
}

#[test]
fn fine_tuning_adds_cents() {
    let input = sine(440.0, 0.5, SECOND);
    // +11 semitones and +100 cents is an octave.
    let output = shifted(11.0, 100.0, &input);
    let tail = &output[SECOND / 4..];
    assert!(power_at(tail, 880.0) > power_at(tail, 830.6) * 10.0);
}

#[test]
fn the_dry_path_lines_up_with_the_latency() {
    let mut rig = Rig::new(&factory());
    rig.set(PITCH, 5.0);
    rig.set(MIX, 0.0);
    let latency = rig.latency() as usize;
    let input = noise(0.5, 4_000, 4);
    let output = rig.mono(&input);
    for (want, got) in input.iter().zip(&output[latency..]) {
        assert!((want - got).abs() < 1.0e-6);
    }
}

#[test]
fn live_changes_do_not_allocate_and_stay_finite() {
    let mut rig = Rig::new(&factory());
    rig.change(PITCH, -24.0);
    rig.change(WINDOW, 10.0);
    let first = rig.mono(&noise(0.5, 4_096, 5));
    rig.change(PITCH, 24.0);
    rig.change(WINDOW, 120.0);
    let second = rig.mono(&noise(0.5, 4_096, 6));
    assert_finite(&first);
    assert_finite(&second);
    assert!(peak(&second) < 1.5);
}

/// Harmonics of `fundamental` up to 4 kHz, shaped by one broad formant at
/// `formant` Hz.
fn voiced(fundamental: f64, formant: f64, frames: usize) -> Vec<f32> {
    let harmonics = (4_000.0 / fundamental) as usize;
    (0..frames)
        .map(|frame| {
            let time = frame as f64 / f64::from(SAMPLE_RATE);
            (1..=harmonics)
                .map(|harmonic| {
                    let freq = fundamental * harmonic as f64;
                    let shape = (-((freq - formant) / 400.0).powi(2)).exp() + 0.02;
                    0.1 * shape * (std::f64::consts::TAU * freq * time).sin()
                })
                .sum::<f64>() as f32
        })
        .collect()
}

/// Spacing of the frequencies `centroid` probes, in Hz. Finer than the
/// probe's resolution, so sidebands of the shifter's crossfade count too.
const PROBE_STEP: usize = 5;

/// The power-weighted mean frequency of `samples` below 4 kHz: where the
/// envelope sits.
fn centroid(samples: &[f32]) -> f64 {
    let (weighted, total) = (PROBE_STEP..4_000)
        .step_by(PROBE_STEP)
        .map(|freq| freq as f64)
        .map(|freq| (freq, tone_power(samples, freq)))
        .fold((0.0, 0.0), |(weighted, total), (freq, power)| {
            (weighted + freq * power, total + power)
        });
    weighted / total
}

fn shifted_with_formants(semitones: f64, formant: f64, input: &[f32]) -> Vec<f32> {
    let mut rig = Rig::new(&factory());
    rig.set(PITCH, semitones);
    rig.set(KEEP_FORMANTS, 1.0);
    rig.set(FORMANT, formant);
    rig.mono(input)
}

#[test]
fn formant_shift_moves_the_envelope_and_keeps_the_pitch() {
    let input = voiced(150.0, 900.0, SECOND);
    let before = centroid(&input[SECOND / 2..]);
    assert!(
        (850.0..=1_000.0).contains(&before),
        "input formant at {before} Hz"
    );
    // Up a fifth: the formant moves up by about half.
    let output = shifted_with_formants(0.0, 7.0, &input);
    let tail = &output[SECOND / 2..];
    let after = centroid(tail);
    assert!(after / before > 1.3, "formant from {before} to {after} Hz");
    // The harmonics stay on 150 Hz.
    let fundamental = peak_frequency(tail, 150.0, 50);
    assert!(
        (1_200.0 * (fundamental / 150.0).log2()).abs() < 3.0,
        "{fundamental} Hz"
    );
    let between = tone_power(tail, 225.0);
    assert!(tone_power(tail, 150.0) > between * 100.0);
}

#[test]
fn kept_formants_stay_put_while_the_pitch_moves() {
    let input = voiced(150.0, 900.0, SECOND);
    let before = centroid(&input[SECOND / 2..]);
    // Formants follow the pitch by default, up by a third.
    let plain = shifted(5.0, 0.0, &input);
    let plain = centroid(&plain[SECOND / 2..]);
    assert!(
        plain / before > 1.2,
        "plain formant from {before} to {plain} Hz"
    );
    // Kept, they stay where they were on the new harmonics.
    let kept = shifted_with_formants(5.0, 0.0, &input);
    let kept = centroid(&kept[SECOND / 2..]);
    assert!(
        (kept / before - 1.0).abs() < 0.08,
        "kept formant from {before} to {kept} Hz"
    );
}

#[test]
fn kept_formants_with_no_shift_pass_the_input_after_the_latency() {
    let mut rig = Rig::new(&factory());
    rig.set(KEEP_FORMANTS, 1.0);
    let latency = rig.latency() as usize;
    assert!(latency > SECOND * 50 / 1_000 / 2);
    let input = noise(0.5, 16_000, 8);
    let output = rig.mono(&input);
    for (want, got) in input.iter().zip(&output[latency..]) {
        assert!((want - got).abs() < 1.0e-4);
    }
}
