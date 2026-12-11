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

use super::filter::slot_id;

/// RMS of `samples` in consecutive windows of `size`.
fn windows(samples: &[f32], size: usize) -> Vec<f32> {
    samples.chunks(size).map(rms).collect()
}

#[test]
fn the_lfo_sweeps_the_cutoff() {
    let mut rig = Rig::new(&factory());
    rig.set(CUTOFF, 1_000.0);
    rig.set(slot_id(0, LFO_AMOUNT), 2.0);
    rig.set(slot_id(0, LFO_RATE), 2.0);
    // A tone two octaves above the cutoff opens and closes with the LFO.
    let output = rig.mono(&sine(4_000.0, 0.25, 48_000));
    assert_finite(&output);
    let levels = windows(&output, 1_200);
    let loudest = levels.iter().copied().fold(0.0, f32::max);
    let quietest = levels.iter().copied().fold(f32::MAX, f32::min);
    assert!(db(loudest) - db(quietest) > 20.0, "{loudest} {quietest}");
    // Unmodulated it stays steady.
    let mut still = Rig::new(&factory());
    let steady = windows(&still.mono(&sine(4_000.0, 0.25, 48_000))[6_000..], 1_200);
    let spread = steady.iter().copied().fold(0.0, f32::max)
        / steady.iter().copied().fold(f32::MAX, f32::min);
    assert!(spread < 1.05, "{spread}");
}

#[test]
fn the_envelope_opens_the_filter_on_loud_input() {
    let mut rig = Rig::new(&factory());
    rig.set(CUTOFF, 300.0);
    rig.set(slot_id(0, ENV_AMOUNT), 4.0);
    let quiet = sine(3_000.0, 0.01, 24_000);
    let loud = sine(3_000.0, 0.5, 24_000);
    let quiet_gain = gain_db(&quiet[SETTLE..], &rig.mono(&quiet)[SETTLE..]);
    rig.reset();
    let loud_gain = gain_db(&loud[SETTLE..], &rig.mono(&loud)[SETTLE..]);
    assert!(loud_gain > quiet_gain + 15.0, "{quiet_gain} {loud_gain}");
}

#[test]
fn slots_run_in_series() {
    let mut rig = Rig::new(&factory());
    rig.set(SLOTS, 2.0);
    rig.set(MODE, f64::from(LOW_PASS));
    rig.set(CUTOFF, 2_000.0);
    rig.set(slot_id(1, SLOT_MODE), f64::from(HIGH_PASS));
    rig.set(slot_id(1, SLOT_CUTOFF), 500.0);
    let level = |rig: &mut Rig, freq: f32| {
        rig.reset();
        let input = sine(freq, 0.25, FRAMES);
        gain_db(&input[SETTLE..], &rig.mono(&input)[SETTLE..])
    };
    // Low-pass then high-pass: a band in the middle.
    assert!(level(&mut rig, 1_000.0).abs() < 3.0);
    assert!(level(&mut rig, 60.0) < -30.0);
    assert!(level(&mut rig, 16_000.0) < -30.0);
}

#[test]
fn zero_mix_passes_the_dry_signal() {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 0.0);
    let input = noise(0.5, 4_096, 3);
    assert_eq!(rig.mono(&input), input);
}

#[test]
fn a_synced_lfo_follows_the_tempo() {
    let mut rig = Rig::new(&factory());
    rig.set(CUTOFF, 1_000.0);
    rig.set(slot_id(0, LFO_AMOUNT), 2.0);
    let half = crate::builtin::dsp::NOTE_LABELS
        .iter()
        .position(|label| *label == "1/2")
        .unwrap_or(0);
    rig.set(slot_id(0, LFO_SYNC), half as f64);
    rig.transport.tempo = 120.0;
    // A half note at 120 bpm is 1 s: one cycle per second.
    let levels = windows(&rig.mono(&sine(4_000.0, 0.25, 96_000)), 2_400);
    let loudest = |range: std::ops::Range<usize>| {
        range
            .max_by(|a, b| levels[*a].total_cmp(&levels[*b]))
            .unwrap_or(0)
    };
    assert_eq!(loudest(20..40) - loudest(0..20), 20);
}
