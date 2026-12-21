use std::f32::consts::TAU;
use std::time::Instant;

use super::config::*;
use super::vocoder::factory;
use crate::builtin::test_support::*;
use crate::registry::ProcessorFactory;
use crate::state::ProcessorState;

const SECOND: usize = SAMPLE_RATE as usize;

/// Power of one frequency in `samples` at the test rate (Goertzel).
fn power_at(samples: &[f32], freq: f32) -> f32 {
    power_at_rate(samples, freq, SAMPLE_RATE)
}

/// Power of one frequency in `samples` at `rate` (Goertzel).
fn power_at_rate(samples: &[f32], freq: f32, rate: u32) -> f32 {
    let omega = TAU * freq / rate as f32;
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

/// A sine at `rate`.
fn sine_at(freq: f32, amp: f32, frames: usize, rate: u32) -> Vec<f32> {
    (0..frames)
        .map(|n| amp * (TAU * freq * n as f32 / rate as f32).sin())
        .collect()
}

/// A naive saw at `rate`: every harmonic of `freq`, for a sidechain carrier.
fn saw_at(freq: f32, amp: f32, frames: usize, rate: u32) -> Vec<f32> {
    (0..frames)
        .map(|n| amp * (2.0 * (freq * n as f32 / rate as f32).fract() - 1.0))
        .collect()
}

/// A rig reading its carrier from the sidechain key.
fn keyed(rate: u32) -> Rig {
    let mut rig = Rig::at(&factory(), rate);
    rig.set(SOURCE, SOURCE_SIDECHAIN as f64);
    rig
}

#[test]
fn the_vocoder_takes_a_sidechain_key() {
    assert!(Rig::new(&factory()).processor.sidechain_input());
}

#[test]
fn a_silent_modulator_silences_a_loud_sidechain_carrier() {
    let mut rig = keyed(SAMPLE_RATE);
    rig.set(SIBILANCE, 1.0);
    let carrier = saw_at(CARRIER_HZ, 0.9, SECOND / 2, SAMPLE_RATE);
    let output = rig.mono_keyed(&vec![0.0; SECOND / 2], &carrier);
    assert!(peak(&output) < 1.0e-6, "{}", peak(&output));
}

#[test]
fn sidechain_mode_with_no_key_plays_no_carrier() {
    let mut rig = keyed(SAMPLE_RATE);
    let output = rig.mono(&noise(0.5, SECOND / 4, 11));
    assert!(peak(&output) < 1.0e-6, "{}", peak(&output));
}

#[test]
fn the_modulator_band_energy_shapes_the_sidechain_carrier_at_every_rate() {
    for rate in [44_100, 48_000, 96_000] {
        let frames = rate as usize;
        let low = CARRIER_HZ * 3.0;
        let high = CARRIER_HZ * 36.0;
        let carrier = saw_at(CARRIER_HZ, 0.5, frames, rate);
        let response = |modulator_hz: f32| {
            let mut rig = keyed(rate);
            let output = rig.mono_keyed(&sine_at(modulator_hz, 0.5, frames, rate), &carrier);
            assert_finite(&output);
            let tail = &output[frames / 2..];
            (
                power_at_rate(tail, low, rate),
                power_at_rate(tail, high, rate),
            )
        };
        let (low_heard, high_quiet) = response(low);
        let (low_quiet, high_heard) = response(high);
        assert!(
            low_heard > low_quiet * 100.0,
            "{rate} Hz: {low_heard} vs {low_quiet}"
        );
        assert!(
            high_heard > high_quiet * 100.0,
            "{rate} Hz: {high_heard} vs {high_quiet}"
        );
    }
}

#[test]
fn the_output_follows_the_sidechain_pitch() {
    let mut rig = keyed(SAMPLE_RATE);
    let carrier = saw_at(220.0, 0.5, SECOND, SAMPLE_RATE);
    let output = rig.mono_keyed(&noise(0.5, SECOND, 12), &carrier);
    let tail = &output[SECOND / 2..];
    assert!(power_at(tail, 660.0) > power_at(tail, 550.0) * 10.0);
    assert!(rms(tail) > 0.01);
}

#[test]
fn sibilance_passes_the_high_band_of_the_input() {
    let hiss = |amount: f64| {
        let mut rig = keyed(SAMPLE_RATE);
        rig.set(SIBILANCE, amount);
        // No key: only the sibilance path can reach the output.
        let output = rig.mono(&sine(9_000.0, 0.5, SECOND / 2));
        rms(&output[SECOND / 4..])
    };
    assert!(hiss(0.0) < 1.0e-6);
    assert!(hiss(1.0) > 0.2, "{}", hiss(1.0));
    let low = {
        let mut rig = keyed(SAMPLE_RATE);
        rig.set(SIBILANCE, 1.0);
        let output = rig.mono(&sine(300.0, 0.5, SECOND / 2));
        rms(&output[SECOND / 4..])
    };
    assert!(low < 0.01, "{low}");
}

#[test]
fn changing_the_band_count_mid_stream_stays_finite_and_click_free() {
    let mut rig = Rig::new(&factory());
    let input = noise(0.5, SECOND / 8, 13);
    let steady = peak(&rig.mono(&input));
    for value in [3.0, 0.0, 2.0, 1.0, 3.0, 0.0, 3.0] {
        rig.change(BANDS, value);
        let output = rig.mono(&input);
        assert_finite(&output);
        assert!(peak(&output) < steady * 3.0, "{value}: {}", peak(&output));
    }
}

#[test]
fn a_non_finite_key_or_input_does_not_poison_the_bands() {
    let mut rig = keyed(SAMPLE_RATE);
    let mut key = saw_at(CARRIER_HZ, 0.5, 4_096, SAMPLE_RATE);
    key[100] = f32::NAN;
    key[200] = f32::INFINITY;
    assert_finite(&rig.mono_keyed(&noise(0.5, 4_096, 14), &key));
    // A NaN input frame may pass through the dry share, but must not stick.
    let mut input = noise(0.5, 4_096, 14);
    input[300] = f32::NAN;
    rig.mono_keyed(&input, &key);
    let clean = rig.mono_keyed(
        &noise(0.5, SECOND / 4, 15),
        &saw_at(CARRIER_HZ, 0.5, SECOND / 4, SAMPLE_RATE),
    );
    assert_finite(&clean);
    assert!(rms(&clean) > 1.0e-3);
}

#[test]
fn the_band_meters_light_the_band_the_input_plays_in() {
    let instance = factory()
        .create(&ProcessorState::default())
        .expect("built-in creates");
    let mut rig = Rig::from_processor(instance.processor, SAMPLE_RATE);
    rig.set(BANDS, 3.0);
    rig.mono(&sine(1_000.0, 0.5, SECOND / 2));
    let bars = instance.controller.spectrum().expect("band meters");
    assert_eq!(bars.len(), 32 * 4);
    let tallest = bars
        .chunks(4)
        .enumerate()
        .max_by(|a, b| a.1[1][1].total_cmp(&b.1[1][1]))
        .map(|(index, _)| index)
        .expect("bars");
    let (low, high) = (LOW_DEFAULT, HIGH_DEFAULT);
    let ratio = (high / low).powf(1.0 / 31.0);
    let centre = low * ratio.powi(tallest as i32);
    assert!(
        (centre / 1_000.0).log2().abs() < 0.5,
        "band {tallest} at {centre} Hz"
    );
    assert!(
        bars.iter()
            .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
    );
    assert!(instance.controller.meters().is_some());
}

/// Run with `cargo test -p studio-plugin --release -- --ignored vocoder_cpu --nocapture`.
#[test]
#[ignore = "benchmark"]
fn vocoder_cpu_benchmark() {
    let seconds = 10;
    let frames = SECOND * seconds;
    let input = noise(0.5, frames, 16);
    let key = saw_at(CARRIER_HZ, 0.5, frames, SAMPLE_RATE);
    for (bands, label) in BANDS_LABELS.iter().enumerate() {
        let mut rig = keyed(SAMPLE_RATE);
        rig.set(BANDS, bands as f64);
        rig.set(SIBILANCE, 0.5);
        let start = Instant::now();
        let output = rig.mono_keyed(&input, &key);
        let elapsed = start.elapsed().as_secs_f64();
        assert_finite(&output);
        println!(
            "vocoder {label} bands: {seconds} s of 48 kHz stereo in {:.1} ms, {:.0}x real time",
            elapsed * 1_000.0,
            seconds as f64 / elapsed
        );
    }
}
