use super::config::*;
use super::maximizer::factory;
use crate::builtin::dynamics_kit::test_signals::*;
use crate::builtin::test_support::*;

const FRAMES: usize = 48_000;
const SETTLE: usize = 12_000;

fn rig(amount: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(AMOUNT, amount);
    rig
}

#[test]
fn no_style_or_amount_passes_the_ceiling() {
    let limit = 10.0_f32.powf(-1.0 / 20.0);
    for style in 0..STYLES.len() {
        for amount in [0.0, 0.5, 1.0] {
            let mut rig = rig(amount);
            rig.set(STYLE, style as f64);
            rig.set(CEILING, -1.0);
            for input in [noise(1.5, FRAMES, 9), hits(1.0, FRAMES)] {
                rig.reset();
                let output = rig.mono(&input);
                assert_finite(&output);
                assert!(peak(&output) <= limit, "style {style} amount {amount}");
            }
        }
    }
}

#[test]
fn more_amount_is_louder_and_denser() {
    let input = hits(0.3, FRAMES);
    let mut previous = f32::MIN;
    for amount in [0.0, 0.5, 1.0] {
        let output = rig(amount).mono(&input);
        let level = db(rms(&output[SETTLE..]));
        assert!(level > previous + 1.0, "amount {amount}: {level} dB");
        previous = level;
    }
    let contrasted = sections(0.3, FRAMES);
    let narrowed = contrast_db(&contrasted) - contrast_db(&rig(1.0).mono(&contrasted));
    assert!(narrowed > 4.0, "gap narrowed {narrowed} dB");
}

#[test]
fn zero_amount_leaves_a_quiet_signal_alone() {
    let mut rig = rig(0.0);
    let input = sine(440.0, 0.2, FRAMES);
    let change = gain_db(&input[SETTLE..], &rig.mono(&input)[SETTLE..]);
    assert!(change.abs() < 0.05, "{change}");
}

#[test]
fn reported_latency_matches_the_impulse() {
    let mut rig = rig(0.0);
    let latency = rig.latency() as usize;
    assert_eq!(latency, 48 + 72);
    let mut input = vec![0.0; 2_048];
    input[100] = 0.5;
    assert_impulse_latency(&rig.mono(&input), 100, latency);
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn fits_the_cpu_budget() {
    assert_within_cpu_budget(&mut rig(1.0));
}

#[test]
fn ships_two_to_four_presets() {
    assert!((2..=4).contains(&preset_count(&factory())));
}
