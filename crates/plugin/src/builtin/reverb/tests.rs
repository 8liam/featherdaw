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

fn cloud(decay_ms: f64) -> Rig {
    let mut rig = rig(decay_ms);
    rig.set(MODE, MODE_CLOUD as f64);
    rig
}

#[test]
fn the_cloud_tail_decays_by_its_decay_time() {
    let mut rig = cloud(1_000.0);
    let response = rig.mono(&impulse(0, 3 * SECOND));
    assert_finite(&response);
    let early = window(&response, 150, 250);
    let late = window(&response, 1_150, 1_250);
    assert!(early > 1.0e-4, "no tail: {early}");
    let drop = db(early) - db(late);
    assert!(drop > 40.0, "dropped {drop} dB in one decay time");
}

#[test]
fn cloud_noise_keeps_its_level_across_decay_times() {
    for decay in [500.0, 5_000.0] {
        let mut rig = cloud(decay);
        rig.set(DAMPING, 0.0);
        let input = noise(0.3, 4 * SECOND, 2);
        let output = rig.mono(&input);
        let ratio = gain_db(&input[2 * SECOND..], &output[2 * SECOND..]);
        assert!(ratio.abs() < 6.0, "decay {decay}: {ratio} dB");
    }
}

#[test]
fn a_hundred_second_decay_stays_bounded_and_falls() {
    for mode in [MODE_CLASSIC, MODE_CLOUD] {
        for (shimmer, pitch) in [(0.0, 0), (1.0, 0), (1.0, 1), (1.0, 2)] {
            let mut rig = rig(DECAY_RANGE.1);
            rig.set(SHIMMER_PITCH, f64::from(pitch));
            rig.set(DECAY_SCALE, DECAY_SCALE_RANGE.1);
            rig.set(SIZE, 1.0);
            rig.set(DAMPING, 0.0);
            rig.set(MODE, mode as f64);
            rig.set(SHIMMER, shimmer);
            let mut input = noise(0.5, SECOND / 2, 4);
            input.resize(10 * SECOND, 0.0);
            let response = rig.mono(&input);
            assert_finite(&response);
            let start = window(&response, 1_000, 2_000);
            let end = window(&response, 8_000, 9_000);
            let label = format!("mode {mode}, shimmer {shimmer} {pitch}: {start} then {end}");
            assert!(peak(&response) < 2.0, "{label}");
            assert!(start > 1.0e-3, "{label}");
            assert!(end < start, "{label}");
        }
    }
}

#[test]
fn the_scale_keeps_the_tail_longer() {
    let plain = rig(4_000.0).mono(&impulse(0, 4 * SECOND));
    let mut scaled = rig(4_000.0);
    scaled.set(DECAY_SCALE, 5.0);
    let long = scaled.mono(&impulse(0, 4 * SECOND));
    assert!(window(&long, 3_000, 3_500) > 10.0 * window(&plain, 3_000, 3_500));
}

/// Tail power at `freq` after a 440 Hz tone, with and without shimmer.
fn shimmer_gain(mode: usize, pitch: usize, freq: f64) -> f64 {
    let tail = |shimmer: f64| {
        let mut rig = rig(4_000.0);
        rig.set(MODE, mode as f64);
        rig.set(SHIMMER, shimmer);
        rig.set(SHIMMER_PITCH, pitch as f64);
        let mut input = sine(440.0, 0.5, SECOND);
        input.resize(3 * SECOND, 0.0);
        let output = rig.mono(&input);
        assert_finite(&output);
        tone_power(&output[3 * SECOND / 2..], freq)
    };
    tail(1.0) / tail(0.0).max(1.0e-30)
}

#[test]
fn shimmer_adds_energy_at_the_shifted_interval() {
    let fifth = 440.0 * 2.0_f64.powf(7.0 / 12.0);
    for mode in [MODE_CLASSIC, MODE_CLOUD] {
        for (pitch, freq) in [(0, 880.0), (1, fifth), (2, 220.0)] {
            let gain = shimmer_gain(mode, pitch, freq);
            assert!(gain > 4.0, "mode {mode}, {freq} Hz: {gain}x");
        }
    }
}

#[test]
fn silence_stays_silent_in_every_mode() {
    for mode in [MODE_CLASSIC, MODE_CLOUD] {
        let mut rig = rig(DECAY_RANGE.1);
        rig.set(DECAY_SCALE, DECAY_SCALE_RANGE.1);
        rig.set(MODE, mode as f64);
        rig.set(SHIMMER, 1.0);
        rig.set(MOD_DEPTH, 1.0);
        rig.set(EARLY, 1.0);
        let output = rig.mono(&vec![0.0; SECOND]);
        assert!(output.iter().all(|sample| *sample == 0.0), "mode {mode}");
    }
}

#[test]
fn cloud_freeze_holds_the_tail() {
    let mut rig = cloud(1_000.0);
    rig.mono(&noise(0.5, SECOND / 2, 3));
    rig.change(FREEZE, 1.0);
    let held = rig.mono(&noise(0.5, 2 * SECOND, 9));
    assert_finite(&held);
    let start = window(&held, 100, 300);
    let end = window(&held, 1_700, 1_900);
    assert!(start > 1.0e-3, "{start}");
    assert!((db(end) - db(start)).abs() < 3.0, "{start} {end}");
}

#[test]
fn switching_modes_stays_finite() {
    let mut rig = rig(3_000.0);
    rig.set(SHIMMER, 0.7);
    for mode in [MODE_CLOUD, MODE_CLASSIC, MODE_CLOUD] {
        rig.change(MODE, mode as f64);
        let output = rig.mono(&noise(0.5, SECOND / 4, 5));
        assert_finite(&output);
        assert!(peak(&output) < 4.0);
    }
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
