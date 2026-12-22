use super::config::*;
use super::layout::{horn_curve, split_curve};
use super::rotary::{Rotary, factory};
use crate::builtin::effect::Effect;
use crate::builtin::test_support::*;
use crate::config::CHANNELS;
use crate::param::ParamId;
use crate::processor::TransportInfo;

const FRAMES: usize = 48_000;
const TAIL: usize = 12_000;

#[test]
fn silence_in_gives_silence_out() {
    let mut rig = Rig::new(&factory());
    rig.set(DRIVE, DRIVE_RANGE.1);
    rig.set(FAST, 1.0);
    let [left, right] = rig.run(&vec![0.0; FRAMES], &vec![0.0; FRAMES]);
    assert!(left.iter().chain(&right).all(|sample| *sample == 0.0));
}

#[test]
fn the_tail_after_noise_is_finite_and_never_subnormal() {
    let mut rig = Rig::new(&factory());
    for (id, value) in [(DRIVE, DRIVE_RANGE.1), (FAST, 1.0), (DOPPLER, 1.0)] {
        rig.set(id, value);
    }
    let mut input = noise(1.0, FRAMES, 7);
    input.extend(vec![0.0; FRAMES * 2]);
    let [left, right] = rig.run(&input, &input);
    for side in [&left, &right] {
        assert_finite(side);
        assert_no_subnormals(side);
        assert!(peak(side) < 4.0, "{}", peak(side));
    }
    assert!(left[FRAMES * 2..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn the_dry_path_is_delayed_by_the_reported_latency() {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 0.0);
    let latency = rig.latency() as usize;
    assert_eq!(latency, 72);
    let output = rig.mono(&impulse(10, 1_024));
    assert!((output[10 + latency] - 1.0).abs() < 1.0e-6);
    let rest: f32 = output.iter().map(|sample| sample.abs()).sum::<f32>() - 1.0;
    assert!(rest.abs() < 1.0e-5, "{rest}");
}

#[test]
fn with_no_motion_the_cabinet_passes_a_tone_at_unity() {
    let mut rig = Rig::new(&factory());
    for (id, value) in [(DOPPLER, 0.0), (AMPLITUDE, 0.0), (DISTANCE, 0.0)] {
        rig.set(id, value);
    }
    for freq in [100.0, 2_000.0] {
        let input = sine(freq, 0.1, FRAMES / 2);
        let output = rig.mono(&input);
        let gain = gain_db(&input[TAIL..], &output[TAIL..]);
        assert!(gain.abs() < 0.3, "{freq} Hz: {gain} dB");
    }
}

/// Frames in each window the level is measured over.
const WINDOW: usize = 480;

/// The spread of window levels in dB, loudest less quietest.
fn level_swing(samples: &[f32]) -> f32 {
    let levels: Vec<f32> = samples.chunks(WINDOW).map(|chunk| db(rms(chunk))).collect();
    let loud = levels.iter().copied().fold(f32::MIN, f32::max);
    let quiet = levels.iter().copied().fold(f32::MAX, f32::min);
    loud - quiet
}

#[test]
fn amplitude_moves_the_level_and_distance_softens_it() {
    let swing = |amplitude: f64, distance: f64| {
        let mut rig = Rig::new(&factory());
        for (id, value) in [
            (DOPPLER, 0.0),
            (AMPLITUDE, amplitude),
            (DISTANCE, distance),
            (FAST, 1.0),
        ] {
            rig.set(id, value);
        }
        let output = rig.mono(&sine(3_000.0, 0.1, FRAMES));
        level_swing(&output[TAIL..])
    };
    let still = swing(0.0, 0.0);
    let close = swing(1.0, 0.0);
    let far = swing(1.0, 1.0);
    assert!(still < 0.5, "still {still}");
    assert!(close > 6.0, "close {close}");
    assert!(far < close - 2.0, "far {far} close {close}");
}

#[test]
fn doppler_moves_the_pitch() {
    let render = |doppler: f64| {
        let mut rig = Rig::new(&factory());
        for (id, value) in [(DOPPLER, doppler), (AMPLITUDE, 0.0), (FAST, 1.0)] {
            rig.set(id, value);
        }
        rig.mono(&sine(3_000.0, 0.1, FRAMES))
    };
    let (still, moved) = (render(0.0), render(1.0));
    let pure = |samples: &[f32]| {
        let tail = &samples[TAIL..];
        tone_power(tail, 3_000.0) / tail.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>()
    };
    assert!(
        pure(&moved) < 0.8 * pure(&still),
        "{} {}",
        pure(&moved),
        pure(&still)
    );
}

#[test]
fn spread_zero_is_mono_and_spread_widens() {
    let sides = |spread: f64| {
        let mut rig = Rig::new(&factory());
        rig.set(SPREAD, spread);
        rig.set(FAST, 1.0);
        let input = sine(2_000.0, 0.1, FRAMES);
        rig.run(&input, &input)
    };
    let [left, right] = sides(0.0);
    assert_eq!(left, right);
    let [left, right] = sides(1.0);
    let difference: f32 = left.iter().zip(&right).map(|(l, r)| (l - r).abs()).sum();
    assert!(difference / left.len() as f32 > 1.0e-3, "{difference}");
}

#[test]
fn rotors_ramp_with_inertia_and_brake_more_gently() {
    let rate = f64::from(SAMPLE_RATE);
    let mut rotary = Rotary::new();
    rotary.prepare(rate, BLOCK);
    let transport = TransportInfo::default();
    let silent = vec![0.0_f32; BLOCK];
    let mut out = [vec![0.0_f32; BLOCK], vec![0.0_f32; BLOCK]];
    let mut run = |rotary: &mut Rotary, seconds: f64| {
        let blocks = (seconds * rate / BLOCK as f64) as usize;
        for _ in 0..blocks {
            let [left, right] = &mut out;
            rotary.render([&silent, &silent], [left, right], &transport);
        }
    };
    assert_eq!(rotary.speeds(), [HORN_SLOW_DEFAULT, DRUM_SLOW_DEFAULT]);
    rotary.set_param(FAST, 1.0);
    // One horn ramp time: the horn is about 63% of the way, the heavier
    // drum well short of that.
    run(&mut rotary, HORN_RAMP_DEFAULT / 1_000.0);
    let share = |speed: f64, slow: f64, fast: f64| (speed - slow) / (fast - slow);
    let [horn, drum] = rotary.speeds();
    let horn_share = share(horn, HORN_SLOW_DEFAULT, HORN_FAST_DEFAULT);
    let drum_share = share(drum, DRUM_SLOW_DEFAULT, DRUM_FAST_DEFAULT);
    assert!((horn_share - 0.632).abs() < 0.02, "horn {horn_share}");
    assert!(drum_share < 0.3, "drum {drum_share}");
    run(&mut rotary, 20.0);
    let [horn, drum] = rotary.speeds();
    assert!((horn - HORN_FAST_DEFAULT).abs() < 1.0e-3, "{horn}");
    assert!((drum - DRUM_FAST_DEFAULT).abs() < 1.0e-2, "{drum}");
    // Braking for the same time gets less far.
    rotary.set_param(FAST, 0.0);
    run(&mut rotary, HORN_RAMP_DEFAULT / 1_000.0);
    let [horn, _] = rotary.speeds();
    let braked = 1.0 - share(horn, HORN_SLOW_DEFAULT, HORN_FAST_DEFAULT);
    assert!(braked < horn_share - 0.1, "braked {braked}");
    assert_eq!(out.len(), CHANNELS);
}

#[test]
fn a_saved_fast_switch_starts_at_full_speed() {
    let mut rotary = Rotary::new();
    rotary.set_param(FAST, 1.0);
    rotary.prepare(f64::from(SAMPLE_RATE), BLOCK);
    assert_eq!(rotary.speeds(), [HORN_FAST_DEFAULT, DRUM_FAST_DEFAULT]);
}

#[test]
fn drive_saturates_loud_input_under_full_scale() {
    let mut rig = Rig::new(&factory());
    for (id, value) in [(DRIVE, 18.0), (DOPPLER, 0.0), (AMPLITUDE, 0.0)] {
        rig.set(id, value);
    }
    let output = rig.mono(&sine(200.0, 1.0, FRAMES / 2));
    assert_finite(&output);
    let tail = &output[TAIL..];
    let third = tone_power(tail, 600.0) / tone_power(tail, 200.0);
    assert!(third > 1.0e-3, "no saturation: {third}");
    assert!(peak(tail) < 1.5, "{}", peak(tail));
}

#[test]
fn the_pictures_stay_in_frame() {
    let value = |id: ParamId| match id.0 {
        HORN_SLOW => HORN_SLOW_DEFAULT,
        HORN_FAST => HORN_FAST_DEFAULT,
        HORN_RAMP => HORN_RAMP_DEFAULT,
        BALANCE => 0.8,
        CROSSOVER => CROSSOVER_DEFAULT,
        _ => 0.0,
    };
    let ramp = horn_curve(&value);
    assert_eq!(ramp.len(), CURVE_POINTS + 1);
    let top = FAST_RANGE.1 as f32;
    assert!((ramp[0][1] - HORN_SLOW_DEFAULT as f32 / top).abs() < 1.0e-3);
    let peak = ramp.iter().map(|[_, y]| *y).fold(0.0, f32::max);
    assert!(
        (peak - HORN_FAST_DEFAULT as f32 / top).abs() < 0.01,
        "{peak}"
    );
    let split = split_curve(&value);
    for points in [&ramp, &split] {
        assert!(
            points
                .iter()
                .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
        );
    }
    // Balance toward the horn: the drum side sits lower.
    assert!(split[0][1] < split[split.len() - 1][1]);
}
