use super::config::*;
use super::soft_clipper::factory;
use crate::builtin::dsp::{Biquad, Coeffs};
use crate::builtin::dynamics_kit::test_signals::*;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;
const SETTLE: usize = 4_800;

fn rig(threshold: f64, oversampling: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(THRESHOLD, threshold);
    rig.set(OVERSAMPLING, oversampling);
    rig
}

#[test]
fn output_never_passes_the_threshold() {
    let limit = 10.0_f32.powf(-6.0 / 20.0);
    for oversampling in [0.0, 1.0, 2.0] {
        for knee in [0.0, 6.0, 12.0] {
            let mut rig = rig(-6.0, oversampling);
            rig.set(KNEE, knee);
            rig.set(INPUT, 12.0);
            for input in [noise(1.0, FRAMES, 5), sweep(30.0, 20_000.0, 1.0, FRAMES)] {
                rig.reset();
                let output = rig.mono(&input);
                assert_finite(&output);
                assert!(
                    peak(&output) <= limit,
                    "{oversampling} {knee}: {}",
                    peak(&output)
                );
            }
        }
    }
}

#[test]
fn clipping_lowers_the_crest_factor() {
    let mut rig = rig(-12.0, 1.0);
    let input = hits(1.0, FRAMES);
    let output = rig.mono(&input);
    let drop = crest_db(&input) - crest_db(&output);
    assert!(drop > 4.0, "crest fell {drop} dB");
}

#[test]
fn reported_latency_matches_the_impulse() {
    for (oversampling, expected) in [(0.0, 0), (1.0, 24), (2.0, 36)] {
        let mut rig = rig(0.0, oversampling);
        assert_eq!(rig.latency() as usize, expected);
        let mut input = vec![0.0; 1_024];
        input[100] = 0.25;
        assert_eq!(
            loudest_frame(&rig.mono(&input)),
            100 + expected,
            "{oversampling}"
        );
    }
}

#[test]
fn quiet_audio_passes_unchanged_after_the_delay() {
    let mut rig = rig(0.0, 2.0);
    let latency = rig.latency() as usize;
    let input = sine(1_000.0, 0.25, FRAMES);
    let output = rig.mono(&input);
    let drift = (SETTLE..FRAMES)
        .map(|n| (output[n] - input[n - latency]).abs())
        .fold(0.0, f32::max);
    assert!(drift < 2.0e-3, "drift {drift}");
}

/// RMS below 5 kHz, where a clipped 9 kHz sine has only aliases.
fn alias_level(output: &[f32]) -> f32 {
    let mut filters = [Biquad::new(); 4];
    let coeffs = Coeffs::butterworth_low_pass(5_000.0, f64::from(SAMPLE_RATE));
    filters.iter_mut().for_each(|f| f.set(coeffs));
    let filtered: Vec<f32> = output
        .iter()
        .map(|s| filters.iter_mut().fold(*s, |x, f| f.process(x)))
        .collect();
    rms(&filtered[SETTLE..])
}

#[test]
fn oversampling_cuts_aliasing() {
    let input = sine(9_000.0, 1.0, FRAMES);
    let mut level = Vec::new();
    for oversampling in [0.0, 2.0] {
        let mut rig = rig(-12.0, oversampling);
        rig.set(KNEE, 0.0);
        level.push(alias_level(&rig.mono(&input)));
    }
    assert!(level[0] > 3.0 * level[1], "aliases {level:?}");
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn fits_the_cpu_budget_at_4x() {
    assert_within_cpu_budget(&mut rig(-6.0, 2.0));
}

#[test]
fn ships_two_to_four_presets() {
    assert!((2..=4).contains(&preset_count(&factory())));
}
