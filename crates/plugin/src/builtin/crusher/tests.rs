use super::config::*;
use super::crusher::factory;
use crate::builtin::test_support::*;

const SECOND: usize = SAMPLE_RATE as usize;

/// A crusher that only does what the test sets.
fn plain() -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(BITS, BITS_RANGE.1);
    rig.set(RATE, f64::from(SAMPLE_RATE));
    rig
}

/// Frames where the output changes value.
fn changes(samples: &[f32]) -> usize {
    samples.windows(2).filter(|pair| pair[0] != pair[1]).count()
}

#[test]
fn full_bits_and_rate_pass_the_input() {
    let input = noise(0.5, 4_096, 2);
    let output = plain().mono(&input);
    for (want, got) in input.iter().zip(&output) {
        assert!((want - got).abs() < 1.0e-6);
    }
}

#[test]
fn a_fractional_rate_holds_samples_at_that_rate() {
    for target in [12_000.0, 7_350.5, 1_000.0] {
        let mut rig = plain();
        rig.set(RATE, target);
        let output = rig.mono(&noise(0.5, SECOND, 3));
        let taken = changes(&output) as f64;
        assert!(
            (taken - target).abs() < target * 0.01 + 2.0,
            "{target}: {taken}"
        );
    }
}

#[test]
fn fractional_bits_give_fractional_level_counts() {
    let levels = |bits: f64| {
        let mut rig = plain();
        rig.set(BITS, bits);
        let mut values: Vec<i64> = rig
            .mono(&sweep(20.0, 200.0, 0.99, SECOND / 2))
            .iter()
            .map(|sample| (sample * 1.0e6).round() as i64)
            .collect();
        values.sort_unstable();
        values.dedup();
        values.len()
    };
    let (three, half, four) = (levels(3.0), levels(3.5), levels(4.0));
    assert!(three <= 9 && four <= 17, "{three} {four}");
    assert!(three < half && half < four, "{three} {half} {four}");
}

#[test]
fn dither_turns_quiet_signal_into_noise() {
    let quiet = sine(100.0, 0.01, SECOND / 2);
    let mut plain_rig = plain();
    plain_rig.set(BITS, 4.0);
    assert!(peak(&plain_rig.mono(&quiet)) == 0.0, "rounds to silence");
    let mut dithered = plain();
    dithered.set(BITS, 4.0);
    dithered.set(DITHER, 1.0);
    assert!(rms(&dithered.mono(&quiet)) > 0.01);
}

#[test]
fn jitter_varies_the_hold_lengths() {
    let spread = |jitter: f64| {
        let mut rig = plain();
        rig.set(RATE, 4_800.0);
        rig.set(JITTER, jitter);
        let output = rig.mono(&noise(0.5, SECOND, 5));
        let mut lengths = Vec::new();
        let mut run = 1;
        for pair in output.windows(2) {
            if pair[0] == pair[1] {
                run += 1;
            } else {
                lengths.push(run);
                run = 1;
            }
        }
        let low = lengths.iter().min().copied().unwrap_or(0);
        let high = lengths.iter().max().copied().unwrap_or(0);
        high - low
    };
    // Rounding in the clock can move one take by a frame either way.
    assert!(spread(0.0) <= 2, "{}", spread(0.0));
    assert!(spread(1.0) >= 8);
}

#[test]
fn smoothing_takes_the_edges_off() {
    let input = noise(0.5, SECOND / 2, 6);
    let mut stepped = plain();
    stepped.set(RATE, 2_000.0);
    let mut smooth = plain();
    smooth.set(RATE, 2_000.0);
    smooth.set(SMOOTH, 1_000.0);
    let jumps = |samples: &[f32]| {
        samples
            .windows(2)
            .map(|pair| (pair[1] - pair[0]).abs())
            .fold(0.0_f32, f32::max)
    };
    assert!(jumps(&smooth.mono(&input)) < jumps(&stepped.mono(&input)) * 0.5);
}

#[test]
fn both_channels_are_taken_together() {
    let mut rig = plain();
    rig.set(RATE, 3_000.0);
    rig.set(JITTER, 1.0);
    let left = noise(0.5, 8_000, 7);
    let right = noise(0.5, 8_000, 8);
    let [out_left, out_right] = rig.run(&left, &right);
    for frame in 1..out_left.len() {
        let left_moved = out_left[frame] != out_left[frame - 1];
        let right_moved = out_right[frame] != out_right[frame - 1];
        assert_eq!(left_moved, right_moved, "frame {frame}");
    }
}
