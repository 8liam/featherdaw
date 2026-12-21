use super::config::*;
use super::rider::factory;
use crate::builtin::dynamics_kit::test_signals::*;
use crate::builtin::test_support::*;

/// Four seconds: the last one is measured.
const FRAMES: usize = 192_000;
const MEASURED: usize = 48_000;

/// A sine whose RMS is `rms_db` dBFS.
fn tone_at(rms_db: f32) -> Vec<f32> {
    sine(
        220.0,
        std::f32::consts::SQRT_2 * 10.0_f32.powf(rms_db / 20.0),
        FRAMES,
    )
}

fn ridden(params: &[(u32, f64)], input: &[f32]) -> Vec<f32> {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    let output = rig.mono(input);
    assert_finite(&output);
    output
}

fn settled_db(samples: &[f32]) -> f32 {
    db(rms(&samples[samples.len() - MEASURED..]))
}

#[test]
fn quiet_and_loud_takes_meet_at_the_target() {
    for level in [-30.0, -10.0] {
        let output = ridden(&[], &tone_at(level));
        let out = settled_db(&output);
        assert!(
            (out - TARGET_DEFAULT as f32).abs() < 1.0,
            "{level} dB in, {out} dB out"
        );
    }
}

#[test]
fn the_range_limits_the_ride() {
    let output = ridden(&[(RANGE, 6.0)], &tone_at(-30.0));
    let out = settled_db(&output);
    assert!((out + 24.0).abs() < 1.0, "{out}");
    let output = ridden(&[(RANGE, 0.0)], &tone_at(-10.0));
    let out = settled_db(&output);
    assert!((out + 10.0).abs() < 0.1, "{out}");
}

#[test]
fn levels_under_the_gate_are_not_boosted() {
    let input = tone_at(-60.0);
    let output = ridden(&[], &input);
    assert!((settled_db(&output) - settled_db(&input)).abs() < 0.1);
}

#[test]
fn a_faster_speed_gets_there_sooner() {
    let input = tone_at(-30.0);
    let early = |speed: f64| {
        let output = ridden(&[(SPEED, speed)], &input);
        db(rms(&output[9_600..14_400]))
    };
    assert!(early(1.0) > early(0.0) + 3.0);
}

#[test]
fn silence_stays_silent_and_there_is_no_latency() {
    let output = ridden(&[(GATE, GATE_RANGE.0)], &vec![0.0; 48_000]);
    assert!(output.iter().all(|s| *s == 0.0));
    assert_eq!(Rig::new(&factory()).latency(), 0);
}

#[test]
fn fits_the_cpu_budget() {
    assert_within_cpu_budget(&mut Rig::new(&factory()));
}

#[test]
fn ships_three_or_more_presets() {
    assert!(preset_count(&factory()) >= 3);
}
