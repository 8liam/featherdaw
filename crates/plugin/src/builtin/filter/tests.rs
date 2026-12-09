use super::config::*;
use super::filter::factory;
use crate::builtin::test_support::*;

const FRAMES: usize = 24_000;
const SETTLE: usize = 6_000;

fn gain_at(mode: u32, cutoff: f64, resonance: f64, freq: f32) -> f32 {
    let mut rig = Rig::new(&factory());
    rig.set(MODE, f64::from(mode));
    rig.set(CUTOFF, cutoff);
    rig.set(RESONANCE, resonance);
    let input = sine(freq, 0.25, FRAMES);
    let output = rig.mono(&input);
    assert_finite(&output);
    gain_db(&input[SETTLE..], &output[SETTLE..])
}

#[test]
fn low_pass_attenuates_above_the_cutoff() {
    assert!(gain_at(LOW_PASS, 1_000.0, 0.3, 100.0).abs() < 0.3);
    // Three octaves up at 12 dB per octave: about -36 dB.
    let high = gain_at(LOW_PASS, 1_000.0, 0.3, 8_000.0);
    assert!(high < -30.0, "8 kHz at {high} dB");
}

#[test]
fn high_pass_attenuates_below_the_cutoff() {
    assert!(gain_at(HIGH_PASS, 2_000.0, 0.3, 12_000.0).abs() < 0.3);
    let low = gain_at(HIGH_PASS, 2_000.0, 0.3, 250.0);
    assert!(low < -30.0, "250 Hz at {low} dB");
}

#[test]
fn band_pass_peaks_at_the_cutoff() {
    let centre = gain_at(BAND_PASS, 1_000.0, 0.7, 1_000.0);
    assert!(centre.abs() < 0.3, "centre {centre} dB");
    assert!(gain_at(BAND_PASS, 1_000.0, 0.7, 100.0) < -12.0);
    assert!(gain_at(BAND_PASS, 1_000.0, 0.7, 10_000.0) < -12.0);
}

#[test]
fn notch_removes_the_cutoff_and_keeps_the_rest() {
    assert!(gain_at(NOTCH, 1_000.0, 0.7, 1_000.0) < -40.0);
    assert!(gain_at(NOTCH, 1_000.0, 0.7, 100.0).abs() < 0.5);
}

#[test]
fn resonance_boosts_the_cutoff_region() {
    let flat = gain_at(LOW_PASS, 1_000.0, 0.0, 1_000.0);
    let peak = gain_at(LOW_PASS, 1_000.0, 0.9, 1_000.0);
    assert!(peak > flat + 10.0, "flat {flat}, resonant {peak}");
}

#[test]
fn drive_saturates_but_stays_finite() {
    let mut rig = Rig::new(&factory());
    rig.set(CUTOFF, 20_000.0);
    rig.set(DRIVE, 24.0);
    let output = rig.mono(&sweep(30.0, 18_000.0, 1.0, FRAMES));
    assert_finite(&output);
    assert!(peak(&output) < 2.0);
}

#[test]
fn extreme_settings_stay_stable() {
    let mut rig = Rig::new(&factory());
    for mode in 0..4 {
        rig.set(MODE, f64::from(mode));
        for cutoff in [20.0, 20_000.0] {
            rig.set(CUTOFF, cutoff);
            rig.set(RESONANCE, 1.0);
            assert_finite(&rig.mono(&noise(1.0, 8_000, 4)));
            assert_finite(&rig.mono(&impulse(0, 4_096)));
        }
    }
}
