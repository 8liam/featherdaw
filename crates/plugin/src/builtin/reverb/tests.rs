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

#[test]
fn freeze_sustains_the_tail_and_ignores_new_input() {
    let mut rig = rig(1_000.0);
    rig.mono(&noise(0.5, SECOND / 2, 3));
    rig.change(FREEZE, 1.0);
    // New input while frozen does not get in.
    let held = rig.mono(&noise(0.5, 3 * SECOND, 9));
    assert_finite(&held);
    let start = window(&held, 100, 300);
    let end = window(&held, 2_700, 2_900);
    assert!(start > 1.0e-3, "{start}");
    assert!((db(end) - db(start)).abs() < 1.5, "{start} {end}");
    // Unfrozen, it decays again.
    rig.change(FREEZE, 0.0);
    let released = rig.mono(&vec![0.0; 2 * SECOND]);
    assert!(window(&released, 1_800, 2_000) < start * 0.01);
}

#[test]
fn early_reflections_arrive_before_the_late_tail() {
    let mut rig = rig(2_000.0);
    rig.set(EARLY, 1.0);
    rig.set(LATE, 0.0);
    let response = rig.mono(&impulse(0, SECOND));
    // The first tap is 4.3 ms after the impulse, the last 51.2 ms.
    let first = (4.3 * 48.0_f64).round() as usize;
    assert!(response[first] > 0.5, "{}", response[first]);
    assert!(peak(&response[..first]) < 1.0e-6);
    assert!(peak(&response[100 * 48..]) < 1.0e-6);
}

#[test]
fn a_synced_predelay_follows_the_tempo() {
    let mut rig = rig(500.0);
    let eighth = crate::builtin::dsp::NOTE_LABELS
        .iter()
        .position(|label| *label == "1/8")
        .unwrap_or(0);
    rig.set(PREDELAY_SYNC, eighth as f64);
    rig.transport.tempo = 120.0;
    // An eighth at 120 bpm is 250 ms.
    let response = rig.mono(&impulse(0, SECOND));
    assert!(peak(&response[..240 * 48]) < 1.0e-6);
    assert!(peak(&response[250 * 48..400 * 48]) > 1.0e-3);
}

#[test]
fn modulation_changes_the_tail_and_stays_finite() {
    let plain = rig(2_000.0).mono(&impulse(0, SECOND));
    let mut moving = rig(2_000.0);
    moving.set(MOD_DEPTH, 1.0);
    moving.set(MOD_RATE, 3.0);
    let modulated = moving.mono(&impulse(0, SECOND));
    assert_finite(&modulated);
    let diff: Vec<f32> = plain.iter().zip(&modulated).map(|(a, b)| a - b).collect();
    assert!(rms(&diff[SECOND / 2..]) > rms(&plain[SECOND / 2..]) * 0.1);
}

#[test]
fn low_damping_thins_the_low_end_of_the_tail() {
    let input = sine(80.0, 0.5, SECOND / 2);
    let mut full = rig(3_000.0);
    full.mono(&input);
    let full_tail = full.mono(&vec![0.0; SECOND]);
    let mut thin = rig(3_000.0);
    thin.set(LOW_DAMPING, 1.0);
    thin.mono(&input);
    let thin_tail = thin.mono(&vec![0.0; SECOND]);
    assert!(window(&thin_tail, 500, 700) < window(&full_tail, 500, 700) * 0.3);
}

#[test]
fn diffusion_changes_the_echo_density() {
    let sparse = {
        let mut rig = rig(1_000.0);
        rig.set(DIFFUSION, 0.0);
        rig.mono(&impulse(0, SECOND / 4))
    };
    let dense = {
        let mut rig = rig(1_000.0);
        rig.set(DIFFUSION, 0.8);
        rig.mono(&impulse(0, SECOND / 4))
    };
    // Count frames carrying real energy in the first 60 ms.
    let busy = |signal: &[f32]| {
        signal[..60 * 48]
            .iter()
            .filter(|s| s.abs() > 1.0e-3)
            .count()
    };
    assert!(
        busy(&dense) > busy(&sparse),
        "{} {}",
        busy(&dense),
        busy(&sparse)
    );
}

/// Render cost with and without comb modulation. Run in release:
/// `cargo test -p studio-plugin --release --lib reverb::tests::modulation_cost -- --ignored --nocapture`
#[test]
#[ignore = "timing, run in release"]
fn modulation_cost() {
    const SECONDS: usize = 10;
    const RUNS: usize = 7;
    const PER_BLOCK: f64 = 512.0;
    let input = noise(0.5, SECONDS * SECOND, 7);
    for depth in [0.0, 0.5] {
        let best = (0..RUNS)
            .map(|_| {
                let mut moving = rig(2_000.0);
                moving.set(MOD_DEPTH, depth);
                let start = std::time::Instant::now();
                std::hint::black_box(moving.run(&input, &input));
                start.elapsed()
            })
            .min()
            .unwrap_or_default();
        let per_block = best.as_nanos() as f64 / (input.len() as f64 / PER_BLOCK);
        println!("mod depth {depth}: {SECONDS} s in {best:?}, {per_block:.0} ns per 512 frames");
    }
}
