use super::config::*;
use super::eq::factory;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;
/// Samples skipped while the filters settle.
const SETTLE: usize = 12_000;

fn rig() -> Rig {
    Rig::new(&factory())
}

fn band(index: u32, offset: u32) -> u32 {
    index * BAND_STRIDE + offset
}

fn measure(rig: &mut Rig, freq: f32) -> f32 {
    rig.reset();
    let input = sine(freq, 0.25, FRAMES);
    let output = rig.mono(&input);
    assert_finite(&output);
    gain_db(&input[SETTLE..], &output[SETTLE..])
}

#[test]
fn default_settings_are_unity() {
    let mut rig = rig();
    let input = noise(0.5, FRAMES, 1);
    let output = rig.mono(&input);
    assert_finite(&output);
    let diff = gain_db(&input[SETTLE..], &output[SETTLE..]);
    assert!(diff.abs() < 0.01, "default EQ gain {diff} dB");
}

#[test]
fn a_peak_boosts_six_db_at_its_centre() {
    let mut rig = rig();
    rig.set(band(3, FREQ), 1_000.0);
    rig.set(band(3, GAIN), 6.0);
    rig.set(band(3, Q), 1.0);
    let at_centre = measure(&mut rig, 1_000.0);
    assert!((at_centre - 6.0).abs() < 0.5, "centre gain {at_centre} dB");
    let far = measure(&mut rig, 100.0);
    assert!(far.abs() < 0.5, "far gain {far} dB");
}

#[test]
fn shelves_move_their_own_side() {
    let mut rig = rig();
    rig.set(band(1, GAIN), 6.0);
    rig.set(band(5, GAIN), -6.0);
    let low = measure(&mut rig, 30.0);
    let mid = measure(&mut rig, 1_000.0);
    let high = measure(&mut rig, 16_000.0);
    assert!((low - 6.0).abs() < 0.7, "low shelf {low} dB");
    assert!(mid.abs() < 0.7, "mid {mid} dB");
    assert!((high + 6.0).abs() < 0.7, "high shelf {high} dB");
}

#[test]
fn cuts_remove_the_extremes() {
    let mut rig = rig();
    rig.set(band(0, ON), 1.0);
    rig.set(band(0, FREQ), 500.0);
    rig.set(band(6, ON), 1.0);
    rig.set(band(6, FREQ), 4_000.0);
    assert!(measure(&mut rig, 50.0) < -20.0);
    assert!(measure(&mut rig, 16_000.0) < -20.0);
    assert!(measure(&mut rig, 1_500.0).abs() < 1.5);
}

#[test]
fn a_disabled_band_does_nothing() {
    let mut rig = rig();
    rig.set(band(3, GAIN), 12.0);
    rig.set(band(3, ON), 0.0);
    assert!(measure(&mut rig, 1_500.0).abs() < 0.05);
}

#[test]
fn a_sweep_and_an_impulse_stay_finite_at_extremes() {
    let mut rig = rig();
    for index in 0..7 {
        rig.set(band(index, FREQ), 20_000.0);
        rig.set(band(index, Q), 10.0);
        rig.set(band(index, ON), 1.0);
        if BANDS[index as usize].kind.has_gain() {
            rig.set(band(index, GAIN), 18.0);
        }
    }
    assert_finite(&rig.mono(&sweep(20.0, 20_000.0, 0.5, FRAMES)));
    assert_finite(&rig.mono(&impulse(0, 4_096)));
}
