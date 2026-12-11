use std::f32::consts::TAU;

use super::config::*;
use super::vocoder::factory;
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

/// MIDI 45 is 110 Hz: the saw carrier has harmonics at multiples of it.
const CARRIER_HZ: f32 = 110.0;

#[test]
fn silence_in_gives_silence_out() {
    let mut rig = Rig::new(&factory());
    assert!(peak(&rig.mono(&vec![0.0; SECOND / 4])) < 1.0e-6);
}

#[test]
fn the_input_spectrum_shapes_the_carrier() {
    let low = CARRIER_HZ * 3.0;
    let high = CARRIER_HZ * 36.0;
    let response = |modulator_hz: f32| {
        let mut rig = Rig::new(&factory());
        let output = rig.mono(&sine(modulator_hz, 0.5, SECOND));
        assert_finite(&output);
        let tail = &output[SECOND / 2..];
        (power_at(tail, low), power_at(tail, high))
    };
    let (low_heard, high_quiet) = response(low);
    let (low_quiet, high_heard) = response(high);
    assert!(low_heard > low_quiet * 100.0, "{low_heard} vs {low_quiet}");
    assert!(
        high_heard > high_quiet * 100.0,
        "{high_heard} vs {high_quiet}"
    );
}

#[test]
fn the_output_plays_the_carrier_pitch() {
    let mut rig = Rig::new(&factory());
    rig.set(PITCH, 57.0);
    let output = rig.mono(&noise(0.5, SECOND, 3));
    let tail = &output[SECOND / 2..];
    // MIDI 57 is 220 Hz; 110 Hz is not one of its harmonics.
    assert!(power_at(tail, 660.0) > power_at(tail, 550.0) * 10.0);
    assert!(rms(tail) > 0.01);
}

#[test]
fn the_level_follows_the_input_and_decays() {
    let mut rig = Rig::new(&factory());
    let mut input = noise(0.5, SECOND / 4, 4);
    input.extend(vec![0.0; SECOND / 2]);
    let output = rig.mono(&input);
    let loud = rms(&output[SECOND / 8..SECOND / 4]);
    let after = rms(&output[SECOND / 2..]);
    assert!(loud > 0.01, "{loud}");
    assert!(after < loud * 0.01, "{after} vs {loud}");
}

#[test]
fn every_carrier_band_count_and_chord_stays_finite() {
    let input = noise(0.8, SECOND / 4, 5);
    for carrier in 0..CARRIER_LABELS.len() {
        for bands in 0..BANDS_LABELS.len() {
            for chord in 0..CHORD_LABELS.len() {
                let mut rig = Rig::new(&factory());
                rig.set(CARRIER, carrier as f64);
                rig.set(BANDS, bands as f64);
                rig.set(CHORD, chord as f64);
                let output = rig.mono(&input);
                assert_finite(&output);
                assert!(peak(&output) < 4.0, "{}", peak(&output));
                assert!(rms(&output) > 1.0e-3);
            }
        }
    }
}

#[test]
fn live_retuning_does_not_allocate() {
    let mut rig = Rig::new(&factory());
    for (id, value) in [
        (BANDS, 2.0),
        (SHIFT, 7.0),
        (WIDTH, 2.0),
        (PITCH, 60.0),
        (CHORD, 4.0),
        (LOW, 300.0),
    ] {
        rig.change(id, value);
    }
    assert_finite(&rig.mono(&noise(0.5, 2_048, 6)));
}

#[test]
fn the_level_holds_across_band_counts() {
    let input = noise(0.5, SECOND, 9);
    for (bands, label) in BANDS_LABELS.iter().enumerate() {
        let mut rig = Rig::new(&factory());
        rig.set(BANDS, bands as f64);
        let output = rig.mono(&input);
        let gain = gain_db(&input[SECOND / 2..], &output[SECOND / 2..]);
        assert!((-12.0..0.0).contains(&gain), "{} bands: {gain} dB", label);
    }
}
