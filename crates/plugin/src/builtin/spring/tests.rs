use super::config::*;
use super::spring::{Spring, factory, transit_ms};
use crate::builtin::dsp::{Biquad, Coeffs};
use crate::builtin::effect::Effect;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;

fn rig(decay_ms: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 1.0);
    rig.set(DECAY, decay_ms);
    rig.set(TONE, 1.0);
    rig
}

/// Frame of the loudest sample of `samples` through a band-pass at `hz`.
fn arrival(samples: &[f32], hz: f64) -> usize {
    let mut filter = Biquad::new();
    filter.set(Coeffs::band_pass(hz, 2.0, f64::from(SAMPLE_RATE)));
    samples
        .iter()
        .map(|sample| filter.process(*sample).abs())
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map_or(0, |(frame, _)| frame)
}

#[test]
fn the_impulse_response_falls_sixty_decibels_over_the_decay_time() {
    for decay_ms in [800.0, 2_000.0, 5_000.0] {
        let mut rig = rig(decay_ms);
        let length = (decay_ms / 1_000.0 * 2.5) as usize * SECOND;
        let response = rig.mono(&impulse(0, length));
        assert_finite(&response);
        let measured = decay_seconds(&response);
        let wanted = decay_ms / 1_000.0;
        println!("spring decay {decay_ms} ms: measured {measured:.3} s");
        assert!(
            (measured - wanted).abs() < 0.25 * wanted,
            "decay {decay_ms} ms measured {measured} s"
        );
    }
}

#[test]
fn each_echo_chirps_with_the_highs_first() {
    let mut rig = rig(400.0);
    rig.set(SPRINGS, 1.0);
    rig.set(DRIP, 1.0);
    let response = rig.mono(&impulse(0, SECOND / 2));
    // The first echo only: up to the start of the second round trip.
    let first = (transit_ms(TENSION_DEFAULT) * 2.0 * 48.0) as usize;
    let echo = &response[..first];
    let high = arrival(echo, 6_000.0);
    let low = arrival(echo, 300.0);
    println!("spring: 6 kHz at frame {high}, 300 Hz at frame {low}");
    // About 15 ms apart at full drip.
    assert!(low > high + 10 * 48, "6 kHz at {high}, 300 Hz at {low}");
}

#[test]
fn without_drip_the_echo_does_not_chirp() {
    let mut rig = rig(400.0);
    rig.set(SPRINGS, 1.0);
    rig.set(DRIP, 0.0);
    let response = rig.mono(&impulse(0, SECOND / 2));
    let first = (transit_ms(TENSION_DEFAULT) * 2.0 * 48.0) as usize;
    let echo = &response[..first];
    let (high, low) = (arrival(echo, 6_000.0), arrival(echo, 300.0));
    assert!(
        high.abs_diff(low) < 3 * 48,
        "6 kHz at {high}, 300 Hz at {low}"
    );
}

#[test]
fn tension_shortens_the_round_trip() {
    let onset = |tension: f64| {
        let mut rig = rig(1_000.0);
        rig.set(SPRINGS, 1.0);
        rig.set(TENSION, tension);
        let response = rig.mono(&impulse(0, SECOND / 4));
        response
            .iter()
            .position(|sample| sample.abs() > 1.0e-3)
            .unwrap_or(response.len())
    };
    assert!(onset(1.0) < onset(0.0));
}

#[test]
fn more_springs_thicken_the_tail() {
    let busy = |springs: f64| {
        let mut rig = rig(1_500.0);
        rig.set(SPRINGS, springs);
        let response = rig.mono(&impulse(0, SECOND / 2));
        response[..SECOND / 4]
            .iter()
            .filter(|sample| sample.abs() > 1.0e-3)
            .count()
    };
    assert!(busy(3.0) > busy(1.0));
}

/// Runs `input` through `spring` as both channels, block by block, and
/// returns the left output.
fn run(spring: &mut Spring, input: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(input.len());
    let (mut left, mut right) = ([0.0_f32; BLOCK], [0.0_f32; BLOCK]);
    for chunk in input.chunks(BLOCK) {
        let frames = chunk.len();
        spring.render(
            [chunk, chunk],
            [&mut left[..frames], &mut right[..frames]],
            &Default::default(),
        );
        out.extend_from_slice(&left[..frames]);
    }
    out
}

/// Silence after a tail must not cost more than audio. Denormal math is
/// what makes it cost more, so rather than time it on a busy machine the
/// test checks that every value the spring holds has settled to zero.
#[test]
fn silence_after_a_tail_settles_every_state_to_zero() {
    let mut spring = Spring::new();
    spring.prepare(f64::from(SAMPLE_RATE), BLOCK);
    for (id, value) in [
        (MIX, 1.0),
        (DECAY, DECAY_RANGE.1),
        (TONE, 1.0),
        (SPRINGS, 3.0),
    ] {
        spring.set_param(id, value);
    }
    run(&mut spring, &noise(0.5, 2 * SECOND, 4));
    spring.set_param(DECAY, DECAY_RANGE.0);
    run(&mut spring, &noise(0.5, 10 * SECOND, 5));
    assert!(!spring.is_settled(), "noise leaves a tail");
    let quiet = run(&mut spring, &vec![0.0; 10 * SECOND]);
    assert_no_subnormals(&quiet);
    assert!(quiet[quiet.len() - SECOND..].iter().all(|s| *s == 0.0));
    assert!(spring.is_settled(), "state left after 10 s of silence");
}

#[test]
fn the_longest_decay_stays_bounded() {
    let mut rig = rig(DECAY_RANGE.1);
    rig.set(SPRINGS, 3.0);
    rig.set(TENSION, 1.0);
    rig.set(DRIP, 1.0);
    let output = rig.mono(&noise(1.0, 6 * SECOND, 7));
    assert_finite(&output);
    assert!(peak(&output) < 8.0, "{}", peak(&output));
}

#[test]
fn the_sides_differ_and_zero_mix_is_dry() {
    let input = noise(0.5, SECOND / 2, 8);
    let [left, right] = rig(1_500.0).run(&input, &input);
    assert_ne!(left, right);
    let mut dry = rig(1_500.0);
    dry.set(MIX, 0.0);
    assert_eq!(dry.mono(&input), input);
}
