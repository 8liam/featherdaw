use std::f32::consts::TAU;

use super::config::*;
use super::waveshaper::factory;
use crate::builtin::test_support::*;

const SECOND: usize = SAMPLE_RATE as usize;

/// A waveshaper with no drive, no oversampling and no DC filter.
fn plain(curve: u32) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(CURVE, f64::from(curve));
    rig.set(DRIVE, 0.0);
    rig.set(OVERSAMPLE, 0.0);
    rig.set(DC_FILTER, 0.0);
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

fn assert_identity(rig: &mut Rig) {
    let input = noise(0.99, 8_192, 4);
    let output = rig.mono(&input);
    for (want, got) in input.iter().zip(&output) {
        assert!((want - got).abs() < 1.0e-5, "{want} vs {got}");
    }
}

#[test]
fn the_line_curve_passes_the_input() {
    assert_identity(&mut plain(LINE));
}

#[test]
fn untouched_drawn_points_draw_a_line() {
    assert_identity(&mut plain(DRAWN));
}

#[test]
fn the_drawn_curve_goes_through_its_points() {
    let mut rig = plain(DRAWN);
    // Halve the top and flatten the middle.
    rig.set(FIRST_POINT + 8, 0.5);
    rig.set(FIRST_POINT + 5, 0.0);
    for (level, want) in [(1.0, 0.5), (0.25, 0.0), (-1.0, -1.0), (0.0, 0.0)] {
        let output = rig.mono(&[level; 64]);
        assert!(
            (output[63] - want).abs() < 1.0e-4,
            "{level} gave {}",
            output[63]
        );
    }
}

#[test]
fn every_curve_stays_in_range_and_finite() {
    for curve in 0..CURVE_LABELS.len() as u32 {
        for oversample in 0..OVERSAMPLE_LABELS.len() {
            let mut rig = Rig::new(&factory());
            rig.set(CURVE, f64::from(curve));
            rig.set(OVERSAMPLE, oversample as f64);
            rig.set(DRIVE, DRIVE_RANGE.1);
            let output = rig.mono(&sweep(30.0, 20_000.0, 1.0, SECOND / 2));
            assert_finite(&output);
            assert!(peak(&output) < 2.5, "curve {curve}: {}", peak(&output));
        }
    }
}

#[test]
fn shaping_adds_harmonics() {
    for curve in [VELVET, BITE, FOLD, STAIRS] {
        let mut rig = plain(curve);
        rig.set(DRIVE, 6.0);
        let output = rig.mono(&sine(500.0, 0.9, SECOND));
        let third = power_at(&output[SECOND / 2..], 1_500.0);
        assert!(third > 1.0e-4, "{}: {third}", CURVE_LABELS[curve as usize]);
    }
}

#[test]
fn lean_adds_even_harmonics_and_velvet_does_not() {
    let second = |curve: u32| {
        let mut rig = plain(curve);
        rig.set(DRIVE, 6.0);
        power_at(&rig.mono(&sine(500.0, 0.9, SECOND))[SECOND / 2..], 1_000.0)
    };
    let (lean, velvet) = (second(LEAN), second(VELVET));
    assert!(lean > 1.0e-3, "lean {lean}");
    assert!(velvet < lean * 0.01, "velvet {velvet}");
}

#[test]
fn the_dc_filter_centres_a_rectified_signal() {
    let mean = |samples: &[f32]| samples.iter().sum::<f32>() / samples.len() as f32;
    let input = sine(200.0, 0.9, SECOND);
    let mut raw = plain(MIRROR);
    let biased = mean(&raw.mono(&input)[SECOND / 2..]);
    let mut filtered = plain(MIRROR);
    filtered.set(DC_FILTER, 1.0);
    let centred = mean(&filtered.mono(&input)[SECOND / 2..]);
    assert!(biased.abs() > 0.1, "raw mean {biased}");
    assert!(centred.abs() < 0.01, "filtered mean {centred}");
}

#[test]
fn oversampling_cuts_aliasing() {
    // Harmonics of 9 kHz above 24 kHz fold back to multiples of 3 kHz.
    let input = sine(9_000.0, 0.9, SECOND);
    let aliased = |oversample: f64| {
        let mut rig = plain(FOLD);
        rig.set(OVERSAMPLE, oversample);
        let output = rig.mono(&input);
        power_at(&output[SECOND / 2..], 3_000.0) / power_at(&output[SECOND / 2..], 9_000.0)
    };
    let (off, twice, four) = (aliased(0.0), aliased(1.0), aliased(2.0));
    assert!(twice < off * 0.25, "off {off}, 2x {twice}");
    assert!(four < off * 0.25, "off {off}, 4x {four}");
}

#[test]
fn live_curve_and_point_changes_do_not_allocate() {
    let mut rig = plain(LINE);
    rig.change(CURVE, f64::from(DRAWN));
    for index in 0..POINTS as u32 {
        rig.change(FIRST_POINT + index, 0.3);
    }
    rig.change(OVERSAMPLE, 2.0);
    let output = rig.mono(&noise(0.5, 1_024, 8));
    assert_finite(&output);
}

/// Renders `input` in 64-frame stretches, as engine automation does, and
/// sets the curve to `value(stretch)` before each.
fn automated(input: &[f32], value: impl Fn(usize) -> f64) -> Vec<f32> {
    const STRETCH: usize = 64;
    let mut rig = Rig::new(&factory());
    let mut out = Vec::with_capacity(input.len());
    for (index, chunk) in input.chunks(STRETCH).enumerate() {
        rig.change(CURVE, value(index));
        out.extend(rig.mono(chunk));
    }
    out
}

/// A ramp on the curve choice that stays on one curve.
fn same_curve_ramp(index: usize) -> f64 {
    f64::from(VELVET) - 0.4 + (index % 80) as f64 * 0.01
}

#[test]
fn an_automated_curve_that_stays_on_one_shape_sounds_like_a_fixed_one() {
    let input = noise(0.8, SECOND / 2, 3);
    let ramped = automated(&input, same_curve_ramp);
    let fixed = automated(&input, |_| f64::from(VELVET));
    assert_eq!(ramped, fixed);
}

/// Cost of curve automation. Run in release:
/// `cargo test -p studio-plugin --release --lib waveshaper::tests::curve_automation_cost -- --ignored --nocapture`
#[test]
#[ignore = "timing, run in release"]
fn curve_automation_cost() {
    const SECONDS: usize = 10;
    const RUNS: usize = 7;
    const PER_BLOCK: f64 = 512.0;
    let input = noise(0.8, SECONDS * SECOND, 3);
    let time = |value: &dyn Fn(usize) -> f64| {
        (0..RUNS)
            .map(|_| {
                let start = std::time::Instant::now();
                std::hint::black_box(automated(&input, value));
                start.elapsed()
            })
            .min()
            .unwrap_or_default()
    };
    for (name, best) in [
        ("fixed", time(&|_| f64::from(VELVET))),
        ("ramp", time(&same_curve_ramp)),
    ] {
        let per_block = best.as_nanos() as f64 / (input.len() as f64 / PER_BLOCK);
        println!("{name}: {SECONDS} s in {best:?}, {per_block:.0} ns per 512 frames");
    }
}
