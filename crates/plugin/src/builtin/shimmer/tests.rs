use super::config::*;
use super::shimmer::{Shimmer, factory};
use crate::builtin::effect::Effect;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;

fn rig(decay_ms: f64, amount: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 1.0);
    rig.set(DECAY, decay_ms);
    rig.set(AMOUNT, amount);
    rig.set(DAMPING, 0.0);
    rig
}

fn window(samples: &[f32], from_ms: usize, to_ms: usize) -> f32 {
    rms(&samples[from_ms * 48..to_ms * 48])
}

/// A tone burst, then silence.
fn burst(freq: f32) -> Vec<f32> {
    let mut input = sine(freq, 0.5, SECOND / 2);
    input.extend(vec![0.0; 3 * SECOND]);
    input
}

#[test]
fn the_impulse_response_falls_sixty_decibels_over_the_decay_time() {
    for decay_ms in [1_500.0, 4_000.0, 10_000.0] {
        let mut rig = rig(decay_ms, 0.0);
        let length = (decay_ms / 1_000.0 * 2.5) as usize * SECOND;
        let response = rig.mono(&impulse(0, length));
        assert_finite(&response);
        let measured = decay_seconds(&response);
        let wanted = decay_ms / 1_000.0;
        println!("shimmer decay {decay_ms} ms: measured {measured:.3} s");
        assert!(
            (measured - wanted).abs() < 0.25 * wanted,
            "decay {decay_ms} ms measured {measured} s"
        );
    }
}

#[test]
fn the_tail_rings_an_octave_above_the_input() {
    let tail = |amount: f64| {
        let output = rig(6_000.0, amount).mono(&burst(440.0));
        tone_power(&output[SECOND..3 * SECOND], 880.0)
    };
    let (dry, shimmered) = (tail(0.0), tail(1.0));
    let gain = 10.0 * (shimmered / dry.max(f64::MIN_POSITIVE)).log10();
    println!("shimmer: 880 Hz {gain:.1} dB over the plain hall");
    assert!(gain > 20.0, "{gain} dB");
}

#[test]
fn each_interval_lands_where_it_should() {
    for (choice, ratio) in [(1.0, 1.5), (2.0, 4.0 / 3.0), (3.0, 0.5)] {
        let mut rig = rig(6_000.0, 1.0);
        rig.set(PITCH, choice);
        let output = rig.mono(&burst(440.0));
        let tail = &output[SECOND..3 * SECOND];
        let target = tone_power(tail, 440.0 * ratio);
        let off = tone_power(tail, 440.0 * ratio * 1.1);
        assert!(target > 10.0 * off, "pitch {choice}: {target} {off}");
    }
}

#[test]
fn freeze_holds_the_hall_and_shuts_the_input() {
    let mut rig = rig(3_000.0, 0.5);
    rig.mono(&noise(0.5, SECOND, 3));
    rig.change(FREEZE, 1.0);
    let held = rig.mono(&noise(1.0, 4 * SECOND, 9));
    assert_finite(&held);
    let start = window(&held, 200, 500);
    let end = window(&held, 3_600, 3_900);
    assert!(start > 1.0e-3, "{start}");
    assert!((db(end) - db(start)).abs() < 1.5, "{start} {end}");
    assert!(peak(&held) < 4.0, "{}", peak(&held));
    rig.change(FREEZE, 0.0);
    let released = rig.mono(&vec![0.0; 8 * SECOND]);
    assert!(window(&released, 7_500, 8_000) < start * 0.01);
}

#[test]
fn the_longest_decay_at_full_shimmer_stays_bounded_and_dies_away() {
    let mut rig = rig(DECAY_RANGE.1, 1.0);
    rig.set(MODULATION, 1.0);
    rig.set(SIZE, 1.0);
    let output = rig.mono(&noise(1.0, 6 * SECOND, 7));
    assert_finite(&output);
    assert!(peak(&output) < 8.0, "{}", peak(&output));
    let tail = rig.mono(&vec![0.0; 4 * SECOND]);
    assert_finite(&tail);
    assert!(peak(&tail) < 8.0, "{}", peak(&tail));
}

/// Silence after a tail must not cost more than audio. Denormal math is
/// what makes it cost more, so rather than time it on a busy machine the
/// test checks that every value the shimmer holds has settled to zero.
#[test]
fn silence_after_a_tail_settles_every_state_to_zero() {
    let mut shimmer = Shimmer::new();
    shimmer.prepare(f64::from(SAMPLE_RATE), BLOCK);
    for (id, value) in [
        (MIX, 1.0),
        (DECAY, DECAY_RANGE.1),
        (AMOUNT, 1.0),
        (DAMPING, 0.0),
    ] {
        shimmer.set_param(id, value);
    }
    render_effect(&mut shimmer, &noise(0.5, 2 * SECOND, 4));
    shimmer.set_param(DECAY, DECAY_RANGE.0);
    render_effect(&mut shimmer, &noise(0.5, 10 * SECOND, 5));
    assert!(!shimmer.is_settled(), "noise leaves a tail");
    let quiet = render_effect(&mut shimmer, &vec![0.0; 10 * SECOND]);
    assert_no_subnormals(&quiet);
    assert!(quiet[quiet.len() - SECOND..].iter().all(|s| *s == 0.0));
    assert!(shimmer.is_settled(), "state left after 10 s of silence");
}

#[test]
fn zero_mix_is_the_dry_signal_and_the_sides_differ() {
    let input = noise(0.5, SECOND / 2, 8);
    let [left, right] = rig(2_000.0, 0.5).run(&input, &input);
    assert_ne!(left, right);
    let mut dry = rig(2_000.0, 0.5);
    dry.set(MIX, 0.0);
    assert_eq!(dry.mono(&input), input);
}
