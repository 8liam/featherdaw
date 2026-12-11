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
