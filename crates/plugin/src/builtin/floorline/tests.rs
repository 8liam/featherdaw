use super::config::*;
use super::floorline::factory;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;
/// Measurements skip the first half second, past the filters' settling.
const SETTLED: usize = SECOND / 2;

fn rig(params: &[(u32, f64)]) -> Rig {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    rig
}

#[test]
fn a_tone_well_under_the_split_nulls_against_the_undriven_path() {
    // 40 Hz is two and a half octaves under a 230 Hz split, where the LR4
    // high-pass leaks about -60 dB into the shaper.
    let input = sine(40.0, 0.5, SECOND);
    let base = [(SPLIT, 230.0), (SHAPE, f64::from(HARD))];
    let mut clean = rig(&base);
    clean.set(DRIVE, 0.0);
    let mut driven = rig(&base);
    driven.set(DRIVE, 18.0);
    let reference = clean.mono(&input);
    let output = driven.mono(&input);
    let residual: Vec<f32> = output.iter().zip(&reference).map(|(a, b)| a - b).collect();
    let null_db = db(rms(&residual[SETTLED..])) - db(rms(&reference[SETTLED..]));
    assert!(null_db < -30.0, "residual {null_db} dB");
    let level = gain_db(&input[SETTLED..], &output[SETTLED..]);
    assert!(level.abs() < 0.2, "sub level moved {level} dB");
}

#[test]
fn the_upper_band_gains_harmonics() {
    let input = sine(1_000.0, 0.5, SECOND);
    let mut rig = rig(&[(DRIVE, 24.0)]);
    let output = rig.mono(&input);
    let third = tone_power(&output[SETTLED..], 3_000.0);
    let fundamental = tone_power(&output[SETTLED..], 1_000.0);
    assert!(
        third > fundamental * 1.0e-2,
        "third {third}, first {fundamental}"
    );
    assert!(tone_power(&input[SETTLED..], 3_000.0) < fundamental * 1.0e-8);
}

#[test]
fn every_shape_adds_harmonics_and_stays_bounded() {
    for kind in [SOFT, HARD, FOLD, ASYM, TUBE, BITTY] {
        let mut rig = rig(&[(SHAPE, f64::from(kind)), (DRIVE, 30.0)]);
        let input = sine(500.0, 0.5, SECOND);
        let output = rig.mono(&input);
        assert_finite(&output);
        assert!(peak(&output) < 2.0, "shape {kind} peak {}", peak(&output));
        let harmonics =
            tone_power(&output[SETTLED..], 1_000.0) + tone_power(&output[SETTLED..], 1_500.0);
        assert!(harmonics > 1.0e-4, "shape {kind} harmonics {harmonics}");
    }
}

#[test]
fn the_sub_is_summed_to_mono() {
    // A pure side signal under the split cancels in a mono sub.
    let left = sine(45.0, 0.5, SECOND);
    let right: Vec<f32> = left.iter().map(|s| -s).collect();
    // Undriven, with the split well above the tone, so the high band leaks
    // next to nothing.
    let base = [(SPLIT, 200.0), (DRIVE, 0.0)];
    let [mono_l, mono_r] = rig(&base).run(&left, &right);
    assert!(
        rms(&mono_l[SETTLED..]) < 0.01,
        "{}",
        rms(&mono_l[SETTLED..])
    );
    let difference: Vec<f32> = mono_l.iter().zip(&mono_r).map(|(l, r)| l - r).collect();
    assert!(rms(&difference[SETTLED..]) < 0.02);
    let [wide_l, _] = rig(&[base[0], base[1], (MONO_SUB, 0.0)]).run(&left, &right);
    assert!(rms(&wide_l[SETTLED..]) > 0.3, "{}", rms(&wide_l[SETTLED..]));
}

#[test]
fn zero_width_folds_the_upper_band_to_mono() {
    let left = sine(1_000.0, 0.5, SECOND);
    let right = sine(1_500.0, 0.5, SECOND);
    let [l, r] = rig(&[(WIDTH, 0.0)]).run(&left, &right);
    let difference: Vec<f32> = l.iter().zip(&r).map(|(l, r)| l - r).collect();
    assert!(peak(&difference) < 1.0e-5, "{}", peak(&difference));
    let [l, r] = rig(&[]).run(&left, &right);
    let difference: Vec<f32> = l.iter().zip(&r).map(|(l, r)| l - r).collect();
    assert!(rms(&difference[SETTLED..]) > 0.1);
}

#[test]
fn zero_mix_and_no_oversampling_sum_flat() {
    // With the shaper blended out the bands add back to an allpass: noise
    // keeps its level.
    let input = noise(0.5, SECOND, 4);
    let mut rig = rig(&[(MIX, 0.0), (OVERSAMPLING, 0.0)]);
    let output = rig.mono(&input);
    let level = gain_db(&input[SETTLED..], &output[SETTLED..]);
    assert!(level.abs() < 0.3, "{level} dB");
}

#[test]
fn latency_follows_the_oversampling_and_lines_the_bands_up() {
    let mut plain = rig(&[(OVERSAMPLING, 0.0), (DRIVE, 0.0)]);
    assert_eq!(plain.latency(), 0);
    for choice in [1.0, 2.0] {
        let mut over = rig(&[(OVERSAMPLING, choice), (DRIVE, 0.0)]);
        let latency = over.latency() as usize;
        assert!(latency > 0);
        // Kept under the halfband filters' roll-off near Nyquist.
        let input = sweep(150.0, 12_000.0, 0.1, SECOND);
        let reference = plain.mono(&input);
        let output = over.mono(&input);
        // Small signals pass the tanh almost linearly, so the oversampled
        // path is the plain one shifted by its latency.
        let residual: Vec<f32> = output[latency..]
            .iter()
            .zip(&reference)
            .map(|(a, b)| a - b)
            .collect();
        let null_db = db(rms(&residual[SETTLED..])) - db(rms(&reference[SETTLED..]));
        assert!(null_db < -30.0, "choice {choice}: {null_db} dB");
        plain.reset();
    }
}

#[test]
fn silence_after_a_burst_stays_clean() {
    for kind in [SOFT, ASYM, TUBE, BITTY] {
        let mut rig = rig(&[(SHAPE, f64::from(kind)), (BIAS, 0.7), (DRIVE, 36.0)]);
        let mut input = noise(0.8, SECOND / 4, 3);
        input.extend(std::iter::repeat_n(0.0, SECOND * 4));
        let [left, right] = rig.run(&input, &input);
        for sample in left.iter().chain(&right) {
            assert!(
                *sample == 0.0 || sample.is_normal(),
                "shape {kind}: {sample}"
            );
        }
        let tail = &left[left.len() - SECOND..];
        assert!(peak(tail) < 1.0e-6, "shape {kind} tail {}", peak(tail));
    }
}

#[test]
fn oversampling_cuts_aliasing() {
    // The fifth harmonic of 9 kHz is 45 kHz and folds down to 3 kHz.
    let input = sine(9_000.0, 0.5, SECOND);
    let aliased_at = |choice: f64| {
        let mut rig = rig(&[
            (SHAPE, f64::from(HARD)),
            (DRIVE, 24.0),
            (OVERSAMPLING, choice),
        ]);
        tone_power(&rig.mono(&input)[SETTLED..], 3_000.0)
    };
    let plain = aliased_at(0.0);
    let four = aliased_at(2.0);
    assert!(four < plain * 0.1, "plain {plain}, 4x {four}");
}

/// The worked example in the `set_peak_controller` docs: controllers drive
/// knob positions, so a peak controller base of 0.667 rests Output at 0 dB
/// and a volume of -0.25 dips it to -9 dB at full level.
#[test]
fn peak_controller_knob_positions_map_onto_the_output_range() {
    use crate::registry::ProcessorFactory;
    use crate::state::ProcessorState;
    let instance = factory()
        .create(&ProcessorState::default())
        .expect("creates");
    let output = instance
        .controller
        .params()
        .iter()
        .find(|param| param.id.0 == OUTPUT)
        .expect("output param");
    let base = 0.667;
    assert!(output.from_normalized(base).abs() < 0.05);
    assert!((output.from_normalized(base - 0.25) + 9.0).abs() < 0.05);
}
