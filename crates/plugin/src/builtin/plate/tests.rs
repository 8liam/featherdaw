use super::config::*;
use super::plate::{Plate, factory};
use crate::builtin::effect::Effect;
use crate::builtin::test_support::*;

const SECOND: usize = 48_000;

fn rig(decay_ms: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 1.0);
    rig.set(DECAY, decay_ms);
    rig.set(PREDELAY, 0.0);
    rig.set(DAMPING, 0.0);
    rig
}

#[test]
fn the_impulse_response_falls_sixty_decibels_over_the_decay_time() {
    for decay_ms in [1_000.0, 2_500.0, 6_000.0] {
        let mut rig = rig(decay_ms);
        let length = (decay_ms / 1_000.0 * 2.5) as usize * SECOND;
        let response = rig.mono(&impulse(0, length));
        assert_finite(&response);
        let measured = decay_seconds(&response);
        let wanted = decay_ms / 1_000.0;
        println!("plate decay {decay_ms} ms: measured {measured:.3} s");
        assert!(
            (measured - wanted).abs() < 0.25 * wanted,
            "decay {decay_ms} ms measured {measured} s"
        );
    }
}

#[test]
fn damping_shortens_the_bright_tail() {
    let open = rig(3_000.0).mono(&impulse(0, 3 * SECOND));
    let mut damped = rig(3_000.0);
    damped.set(DAMPING, 1.0);
    let damped = damped.mono(&impulse(0, 3 * SECOND));
    assert!(decay_seconds(&damped) < decay_seconds(&open));
}

#[test]
fn the_tail_is_dense_within_a_few_milliseconds() {
    let response = rig(2_000.0).mono(&impulse(0, SECOND / 2));
    // Between 50 and 150 ms, most frames carry the tail.
    let busy = response[50 * 48..150 * 48]
        .iter()
        .filter(|sample| sample.abs() > 1.0e-4)
        .count();
    assert!(busy > 4_000, "{busy} of 4800 frames");
}

/// Silence after a tail must not cost more than audio. Denormal math is
/// what makes it cost more, so rather than time it on a busy machine the
/// test checks that every value the plate holds has settled to zero.
#[test]
fn silence_after_a_tail_settles_every_state_to_zero() {
    let mut plate = Plate::new();
    plate.prepare(f64::from(SAMPLE_RATE), BLOCK);
    for (id, value) in [
        (MIX, 1.0),
        (DECAY, 20_000.0),
        (PREDELAY, 0.0),
        (DAMPING, 0.0),
    ] {
        plate.set_param(id, value);
    }
    render_effect(&mut plate, &noise(0.5, 2 * SECOND, 4));
    plate.set_param(DECAY, 200.0);
    render_effect(&mut plate, &noise(0.5, 10 * SECOND, 5));
    assert!(!plate.is_settled(), "noise leaves a tail");
    let quiet = render_effect(&mut plate, &vec![0.0; 10 * SECOND]);
    assert_no_subnormals(&quiet);
    assert!(quiet[quiet.len() - SECOND..].iter().all(|s| *s == 0.0));
    assert!(plate.is_settled(), "state left after 10 s of silence");
}

#[test]
fn the_longest_decay_with_full_modulation_stays_bounded() {
    let mut rig = rig(DECAY_RANGE.1);
    rig.set(MODULATION, 1.0);
    let output = rig.mono(&noise(1.0, 6 * SECOND, 7));
    assert_finite(&output);
    assert!(peak(&output) < 8.0, "{}", peak(&output));
    let tail = rig.mono(&vec![0.0; 2 * SECOND]);
    assert!(rms(&tail[SECOND..]) > 1.0e-3, "a 20 s tail holds on");
}

#[test]
fn zero_width_makes_the_wet_signal_mono_and_full_width_differs() {
    let mut narrow = rig(1_500.0);
    narrow.set(WIDTH, 0.0);
    let input = noise(0.5, SECOND / 2, 8);
    let [left, right] = narrow.run(&input, &input);
    assert_eq!(left, right);
    let [left, right] = rig(1_500.0).run(&input, &input);
    assert!(
        rms(&left
            .iter()
            .zip(&right)
            .map(|(l, r)| l - r)
            .collect::<Vec<_>>())
            > 1.0e-3
    );
}

#[test]
fn zero_mix_is_the_dry_signal() {
    let mut rig = rig(1_000.0);
    rig.set(MIX, 0.0);
    let input = noise(0.5, 4_096, 6);
    assert_eq!(rig.mono(&input), input);
}

#[test]
fn predelay_holds_the_tail_back() {
    let mut rig = rig(1_000.0);
    rig.set(PREDELAY, 100.0);
    let response = rig.mono(&impulse(0, SECOND));
    assert!(response[..4_800].iter().all(|sample| *sample == 0.0));
    assert!(peak(&response[4_800..]) > 0.0);
}

/// FNV-1a over the bits of both channels, with negative zeros counted as
/// positive: the faster all-pass reads may flip the sign of a zero.
fn hash(output: &[Vec<f32>; 2]) -> u64 {
    output
        .iter()
        .flatten()
        .flat_map(|sample| (sample + 0.0).to_bits().to_le_bytes())
        .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
        })
}

/// The plate renders exactly as it did before its hot loop was reworked.
/// The hashes are for the Apple silicon libm, whose `sinf` the LFO calls.
/// Optimised builds fuse its sine and cosine into one `__sincosf_stret`
/// call, which rounds differently, so they have hashes of their own.
#[test]
#[cfg_attr(
    not(all(target_os = "macos", target_arch = "aarch64")),
    ignore = "the hashes are for the Apple silicon libm"
)]
fn the_plate_renders_as_before() {
    const FRAMES: usize = 3 * SECOND;
    /// Saved parameters, then the debug and the optimised hash.
    type Case = (&'static [(u32, f64)], u64, u64);
    const CASES: [Case; 2] = [
        (&[], 0x87fa_d339_71d1_3036, 0xb4f7_7417_d34f_5545),
        (
            &[
                (PREDELAY, 35.0),
                (DECAY, 6_000.0),
                (DAMPING, 0.6),
                (MODULATION, 1.0),
                (WIDTH, 0.4),
                (MIX, 0.7),
            ],
            0x0298_71ea_6957_aec7,
            0x75c1_0780_c873_8008,
        ),
    ];
    let left = noise(0.4, FRAMES, 7);
    let right = sweep(40.0, 12_000.0, 0.3, FRAMES);
    let hashes = CASES.map(|(params, _, _)| {
        let hash = hash(&Rig::with_state(&factory(), params).run(&left, &right));
        println!("plate {params:?}: {hash:#018x}");
        hash
    });
    for ((params, debug, release), hash) in CASES.iter().zip(hashes) {
        let expected = if cfg!(debug_assertions) {
            debug
        } else {
            release
        };
        assert_eq!(hash, *expected, "{params:?}");
    }
}
