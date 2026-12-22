use super::config::*;
use super::factory;
use super::layout::splits;
use super::multiband::band_id;
use crate::builtin::dynamics_kit::MAX_BANDS;
use crate::builtin::dynamics_kit::test_signals::*;
use crate::builtin::test_support::*;
use crate::layout::response_hz;
use crate::param::ParamId;
use crate::registry::{ProcessorFactory, Readout};
use crate::state::ProcessorState;

const FRAMES: usize = 48_000;
const SETTLE: usize = 12_000;

/// Every band left alone: threshold at 0 dB, ratio 1.
fn transparent(bands: usize) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(BANDS, bands as f64);
    rig.set(CEILING, 0.0);
    for band in 0..MAX_BANDS {
        rig.set(band_id(band, BAND_THRESHOLD), 0.0);
        rig.set(band_id(band, BAND_RATIO), 1.0);
    }
    rig
}

#[test]
fn bands_sum_flat_when_nothing_compresses() {
    for bands in 3..=MAX_BANDS {
        let mut rig = transparent(bands);
        for freq in [50.0, 150.0, 1_000.0, 2_500.0, 6_000.0, 12_000.0, 16_000.0] {
            rig.reset();
            let input = sine(freq, 0.25, FRAMES);
            let output = rig.mono(&input);
            assert_finite(&output);
            let change = gain_db(&input[SETTLE..], &output[SETTLE..]);
            assert!(
                change.abs() < 0.05,
                "{bands} bands at {freq} Hz: {change} dB"
            );
        }
    }
}

#[test]
fn reported_latency_matches_the_impulse() {
    let mut rig = transparent(3);
    let latency = rig.latency() as usize;
    // 2 ms band lookahead plus 1.5 ms limiter lookahead at 48 kHz.
    assert_eq!(latency, 96 + 72);
    let mut input = vec![0.0; 2_048];
    input[100] = 0.5;
    assert_impulse_latency(&rig.mono(&input), 100, latency);
    rig.set(LOOKAHEAD, 10.0);
    assert_eq!(rig.latency(), 480 + 72);
    rig.set(LOOKAHEAD, 0.0);
    assert_eq!(rig.latency(), 72);
}

#[test]
fn loud_input_never_passes_the_ceiling() {
    let mut rig = Rig::new(&factory());
    rig.set(CEILING, -1.0);
    rig.set(INPUT, 24.0);
    let limit = 10.0_f32.powf(-1.0 / 20.0);
    for input in [
        noise(1.0, FRAMES, 3),
        hits(1.0, FRAMES),
        sweep(30.0, 18_000.0, 1.0, FRAMES),
    ] {
        rig.reset();
        let output = rig.mono(&input);
        assert_finite(&output);
        assert!(peak(&output) <= limit, "peak {}", peak(&output));
        assert!(peak(&output) > limit * 0.9);
    }
}

#[test]
fn compression_narrows_the_gap_between_loud_and_quiet() {
    let mut rig = Rig::new(&factory());
    for band in 0..MAX_BANDS {
        rig.set(band_id(band, BAND_THRESHOLD), -30.0);
        rig.set(band_id(band, BAND_RATIO), 8.0);
        rig.set(band_id(band, BAND_ATTACK), 1.0);
        rig.set(band_id(band, BAND_RELEASE), 40.0);
    }
    let input = sections(0.5, FRAMES);
    let narrowed = contrast_db(&input) - contrast_db(&rig.mono(&input));
    assert!(narrowed > 10.0, "gap narrowed {narrowed} dB");
}

#[test]
fn a_limiting_band_only_touches_its_range() {
    let mut rig = transparent(3);
    rig.set(band_id(0, BAND_THRESHOLD), -20.0);
    rig.set(band_id(0, BAND_LIMIT), 1.0);
    let low = sine(60.0, 0.5, FRAMES);
    let high = sine(5_000.0, 0.5, FRAMES);
    let squashed = gain_db(&low[SETTLE..], &rig.mono(&low)[SETTLE..]);
    rig.reset();
    let kept = gain_db(&high[SETTLE..], &rig.mono(&high)[SETTLE..]);
    assert!(squashed < -10.0, "low band {squashed} dB");
    assert!(kept.abs() < 0.1, "high band {kept} dB");
}

#[test]
fn band_gain_lifts_one_band() {
    let mut rig = transparent(3);
    rig.set(band_id(2, BAND_GAIN), 6.0);
    let input = sine(10_000.0, 0.1, FRAMES);
    let change = gain_db(&input[SETTLE..], &rig.mono(&input)[SETTLE..]);
    assert!((change - 6.0).abs() < 0.1, "{change}");
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn five_bands_with_lookahead_fit_the_cpu_budget() {
    let mut rig = Rig::new(&factory());
    rig.set(BANDS, 5.0);
    rig.set(LOOKAHEAD, 10.0);
    assert_within_cpu_budget(&mut rig);
}

#[test]
fn ships_eight_presets() {
    assert_eq!(preset_count(&factory()), 8);
}

/// `transparent(3)` with band 1 compressing hard-kneed at `threshold`.
fn low_band(threshold: f64, ratio: f64) -> Rig {
    let mut rig = transparent(3);
    rig.set(band_id(0, BAND_THRESHOLD), threshold);
    rig.set(band_id(0, BAND_RATIO), ratio);
    rig.set(band_id(0, BAND_KNEE), 0.0);
    rig
}

/// A steady level of `level` dBFS. All of it lands in band 1, and the
/// detector settles on it exactly.
fn steady(level: f32) -> Vec<f32> {
    vec![10.0_f32.powf(level / 20.0); FRAMES]
}

/// Settled output level of band 1 for `steady(level)`, in dBFS.
fn settled(rig: &mut Rig, level: f32) -> f32 {
    rig.reset();
    db(rig.mono(&steady(level))[FRAMES - 1])
}

#[test]
fn steady_reduction_matches_the_ratio() {
    for ratio in [1.5_f32, 2.0, 4.0, 10.0, 20.0] {
        for threshold in [-40.0_f32, -24.0, -12.0] {
            let mut rig = low_band(f64::from(threshold), f64::from(ratio));
            let out = settled(&mut rig, -6.0);
            let wanted = threshold + (-6.0 - threshold) / ratio;
            assert!(
                (out - wanted).abs() < 0.05,
                "{ratio}:1 over {threshold} dB: {out} dB, wanted {wanted}"
            );
        }
    }
}

#[test]
fn a_tone_in_the_mid_band_is_reduced_by_its_ratio() {
    let mut rig = transparent(3);
    rig.set(band_id(1, BAND_THRESHOLD), -26.0);
    rig.set(band_id(1, BAND_RATIO), 4.0);
    rig.set(band_id(1, BAND_ATTACK), 0.1);
    rig.set(band_id(1, BAND_RELEASE), 2_000.0);
    // Peaks at -6 dBFS, 20 dB over: 15 dB off, less the little the peak
    // follower rides under a sine's crests.
    let input = sine(612.0, 0.501_187, FRAMES);
    let change = gain_db(&input[SETTLE..], &rig.mono(&input)[SETTLE..]);
    assert!((change + 15.0).abs() < 0.5, "{change} dB");
}

#[test]
fn the_knee_eases_in_around_the_threshold() {
    let mut rig = low_band(-20.0, 4.0);
    assert!((settled(&mut rig, -20.0) + 20.0).abs() < 0.05);
    rig.set(band_id(0, BAND_KNEE), 24.0);
    // At the threshold a soft knee takes slope * knee / 8.
    assert!((settled(&mut rig, -20.0) + 22.25).abs() < 0.05);
}

#[test]
fn upward_compression_lifts_quiet_levels_but_not_silence() {
    let mut rig = low_band(0.0, 1.0);
    rig.set(band_id(0, BAND_UP_THRESHOLD), -30.0);
    rig.set(band_id(0, BAND_UPWARD), 0.5);
    assert!((settled(&mut rig, -50.0) + 40.0).abs() < 0.05);
    assert!((settled(&mut rig, -20.0) + 20.0).abs() < 0.05);
    assert!((settled(&mut rig, -90.0) + 90.0).abs() < 0.05);
    // The lift stops at 36 dB.
    rig.set(band_id(0, BAND_UP_THRESHOLD), -10.0);
    rig.set(band_id(0, BAND_UPWARD), 1.0);
    assert!((settled(&mut rig, -60.0) + 24.0).abs() < 0.05);
}

#[test]
fn depth_scales_the_dynamics_and_mix_blends_without_combing() {
    let mut rig = low_band(-30.0, 4.0);
    rig.set(DEPTH, 0.5);
    // 24 dB over takes 18 dB off at full depth.
    assert!((settled(&mut rig, -6.0) + 15.0).abs() < 0.05);
    // At depth 0 any blend of the two paths is flat, even at a crossover.
    for bands in 3..=MAX_BANDS {
        for mix in [0.0, 0.5, 1.0] {
            let mut rig = Rig::new(&factory());
            rig.set(CEILING, 0.0);
            rig.set(BANDS, bands as f64);
            rig.set(DEPTH, 0.0);
            rig.set(MIX, mix);
            for freq in [
                40.0, 149.0, 700.0, 2_500.0, 3_100.0, 6_000.0, 12_000.0, 17_000.0,
            ] {
                rig.reset();
                let input = sine(freq, 0.5, FRAMES);
                let change = gain_db(&input[SETTLE..], &rig.mono(&input)[SETTLE..]);
                assert!(change.abs() < 0.1, "{bands} bands, {freq} Hz: {change} dB");
            }
        }
    }
}

#[test]
fn mix_at_zero_undoes_the_compression() {
    let mut rig = low_band(-40.0, 20.0);
    rig.set(MIX, 0.0);
    assert!((settled(&mut rig, -6.0) + 6.0).abs() < 0.05);
    rig.set(OUTPUT, -4.0);
    assert!((settled(&mut rig, -6.0) + 10.0).abs() < 0.05);
}

#[test]
fn solo_mutes_the_other_bands_and_bypass_leaves_one_alone() {
    let low = sine(50.0, 0.25, FRAMES);
    let high = sine(9_000.0, 0.25, FRAMES);
    let level = |rig: &mut Rig, input: &[f32]| {
        rig.reset();
        gain_db(&input[SETTLE..], &rig.mono(input)[SETTLE..])
    };
    let mut rig = transparent(3);
    rig.set(band_id(2, BAND_SOLO), 1.0);
    assert!(level(&mut rig, &low) < -80.0);
    assert!(level(&mut rig, &high).abs() < 0.1);
    // A solo on a band that is not in use mutes nothing.
    let mut rig = transparent(3);
    rig.set(band_id(4, BAND_SOLO), 1.0);
    assert!(level(&mut rig, &low).abs() < 0.1);

    let mut rig = low_band(-40.0, 10.0);
    rig.set(band_id(0, BAND_GAIN), 6.0);
    assert!(level(&mut rig, &low) < -10.0);
    rig.set(band_id(0, BAND_BYPASS), 1.0);
    assert!(level(&mut rig, &low).abs() < 0.1);
}

#[test]
fn a_sidechain_drives_only_the_bands_it_sounds_in() {
    let mut rig = Rig::new(&factory());
    assert!(rig.processor.sidechain_input());
    for band in 0..MAX_BANDS {
        rig.set(band_id(band, BAND_THRESHOLD), -30.0);
        rig.set(band_id(band, BAND_RATIO), 10.0);
    }
    rig.set(SIDECHAIN, 1.0);
    let low = sine(60.0, 0.25, FRAMES);
    let high = sine(6_000.0, 0.25, FRAMES);
    let key = sine(60.0, 0.9, FRAMES);
    let change = |rig: &mut Rig, input: &[f32], key: &[f32]| {
        rig.reset();
        gain_db(&input[SETTLE..], &rig.mono_keyed(input, key)[SETTLE..])
    };
    assert!(change(&mut rig, &low, &key) < -10.0);
    assert!(change(&mut rig, &high, &key).abs() < 0.2);
    // External with nothing routed in hears silence.
    rig.reset();
    let unkeyed = gain_db(&low[SETTLE..], &rig.mono(&low)[SETTLE..]);
    assert!(unkeyed.abs() < 0.1, "{unkeyed}");
}

#[test]
fn a_tail_into_silence_has_no_subnormals() {
    let mut rig = Rig::new(&factory());
    rig.set(BANDS, 5.0);
    for band in 0..MAX_BANDS {
        rig.set(band_id(band, BAND_UPWARD), 1.0);
        rig.set(band_id(band, BAND_RELEASE), 5.0);
    }
    let mut input = noise(0.5, SETTLE, 5);
    input.resize(FRAMES * 4, 0.0);
    let output = rig.mono(&input);
    assert_finite(&output);
    assert_no_subnormals(&output);
    assert_eq!(output.last(), Some(&0.0));
}

#[test]
fn random_extremes_stay_finite_and_under_the_ceiling() {
    let instance = factory()
        .create(&ProcessorState::default())
        .expect("builds");
    let params = instance.controller.params();
    let picks = noise(1.0, params.len() * 40, 17);
    let input = noise(4.0, 4_800, 23);
    for picks in picks.chunks(params.len()) {
        let state: Vec<(u32, f64)> = params
            .iter()
            .zip(picks)
            .map(|(param, pick)| (param.id.0, if *pick < 0.0 { param.min } else { param.max }))
            .collect();
        let mut rig = Rig::with_state(&factory(), &state);
        let output = rig.mono_keyed(&input, &input);
        assert_finite(&output);
        assert!(peak(&output) <= 1.0, "{}", peak(&output));
    }
}

#[test]
fn the_editor_reads_a_gain_meter_per_band_and_the_spectrum() {
    let mut state = ProcessorState::default();
    let mut set = |id: u32, value: f64| state.set_param(ParamId(id), Some(value));
    set(band_id(0, BAND_THRESHOLD), -30.0);
    set(band_id(0, BAND_RATIO), 10.0);
    set(band_id(1, BAND_BYPASS), 1.0);
    set(band_id(2, BAND_UPWARD), 1.0);
    let instance = factory().create(&state).expect("builds");
    let mut rig = Rig::from_processor(instance.processor, SAMPLE_RATE);
    let input: Vec<f32> = sine(60.0, 0.5, FRAMES)
        .iter()
        .zip(sine(9_000.0, 0.003, FRAMES))
        .map(|(low, high)| low + high)
        .collect();
    rig.mono(&input);
    let Some(Readout::Gain(gain)) = instance.controller.readout() else {
        unreachable!("the multiband reports gain meters");
    };
    let shown: Vec<_> = gain.meters.iter().flatten().collect();
    assert_eq!(shown.len(), 3, "one per band in use");
    assert!(shown[0].db < -10.0, "{shown:?}");
    assert_eq!(shown[1].db, 0.0);
    assert!(shown[2].db > 5.0, "{shown:?}");
    let spectrum = instance.controller.spectrum().expect("a spectrum");
    let loudest = spectrum
        .iter()
        .max_by(|a, b| a[1].total_cmp(&b[1]))
        .expect("points");
    // One FFT bin is 23 Hz wide down here.
    assert!(response_hz(f64::from(loudest[0])) < 100.0, "{loudest:?}");
    let reading = instance.controller.meters().expect("meters");
    assert!(reading.reduction_db > 10.0);
}

#[test]
fn a_crossover_handle_shows_for_each_split_in_use() {
    for bands in 3..=MAX_BANDS {
        let value = |id: ParamId| if id.0 == BANDS { bands as f64 } else { 0.0 };
        let ids: Vec<u32> = splits(&value).iter().map(|id| id.0).collect();
        let wanted: Vec<u32> = (0..bands as u32 - 1).map(|k| CROSSOVER_BASE + k).collect();
        assert_eq!(ids, wanted);
    }
}
