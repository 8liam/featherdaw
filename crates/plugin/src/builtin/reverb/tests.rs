use super::config::*;
use super::reverb::factory;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;

fn rig(decay_ms: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 1.0);
    rig.set(DECAY, decay_ms);
    rig.set(PREDELAY, 0.0);
    rig
}

fn window(samples: &[f32], from_ms: usize, to_ms: usize) -> f32 {
    rms(&samples[from_ms * 48..to_ms * 48])
}

#[test]
fn the_impulse_response_decays_by_sixty_decibels_per_decay_time() {
    let mut rig = rig(1_000.0);
    let response = rig.mono(&impulse(0, 4 * SECOND));
    assert_finite(&response);
    let early = window(&response, 100, 200);
    let late = window(&response, 1_100, 1_200);
    assert!(early > 1.0e-4, "no tail: {early}");
    let drop = db(early) - db(late);
    // Damping speeds the fall, so ask for at least 40 dB.
    assert!(drop > 40.0, "dropped {drop} dB in one decay time");
}

#[test]
fn a_longer_decay_keeps_the_tail_longer() {
    let short = rig(500.0).mono(&impulse(0, 3 * SECOND));
    let long = rig(8_000.0).mono(&impulse(0, 3 * SECOND));
    assert!(window(&long, 1_500, 2_000) > 10.0 * window(&short, 1_500, 2_000));
}

#[test]
fn noise_keeps_its_level_across_decay_times() {
    for decay in [300.0, 3_000.0] {
        let mut rig = rig(decay);
        rig.set(DAMPING, 0.0);
        let input = noise(0.3, 4 * SECOND, 2);
        let output = rig.mono(&input);
        let ratio = gain_db(&input[SECOND..], &output[SECOND..]);
        assert!(ratio.abs() < 4.0, "decay {decay}: {ratio} dB");
    }
}

#[test]
fn predelay_holds_the_tail_back() {
    let mut rig = rig(1_000.0);
    rig.set(PREDELAY, 50.0);
    let response = rig.mono(&impulse(0, SECOND));
    assert!(response[..2_400].iter().all(|sample| *sample == 0.0));
    assert!(peak(&response[2_400..]) > 0.0);
}

#[test]
fn zero_mix_is_the_dry_signal() {
    let mut rig = rig(1_000.0);
    rig.set(MIX, 0.0);
    let input = noise(0.5, 4_096, 6);
    assert_eq!(rig.mono(&input), input);
}

#[test]
fn zero_width_makes_the_wet_signal_mono() {
    let mut rig = rig(1_000.0);
    rig.set(WIDTH, 0.0);
    let input = noise(0.5, SECOND / 2, 8);
    let [left, right] = rig.run(&input, &input);
    assert_eq!(left, right);
    assert!(peak(&left) > 0.01);
}

#[test]
fn size_and_extreme_settings_stay_finite() {
    let mut rig = rig(20_000.0);
    for size in [0.0, 1.0, 0.3] {
        rig.set(SIZE, size);
        rig.set(DAMPING, 0.0);
        assert_finite(&rig.mono(&noise(1.0, SECOND / 2, 3)));
    }
}
