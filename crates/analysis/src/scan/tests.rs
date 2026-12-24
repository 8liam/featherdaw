#![allow(clippy::unwrap_used, reason = "test")]

use super::*;

const RATE: u32 = 44_100;

fn sine(hz: f32, gain: f32) -> Vec<f32> {
    (0..RATE as usize)
        .map(|i| (i as f32 / RATE as f32 * hz * std::f32::consts::TAU).sin() * gain)
        .collect()
}

#[test]
fn the_ear_weight_favours_the_middle() {
    assert!((ear_weight(1_000.0) - 1.0).abs() < 1e-3);
    // A-weighting: about -26 dB at 63 Hz.
    let low = 10.0 * ear_weight(63.0).log10();
    assert!((low + 26.2).abs() < 0.5, "{low}");
}

#[test]
fn width_tells_mono_from_wide() {
    let tone = sine(440.0, 0.5);
    let flipped: Vec<f32> = tone.iter().map(|v| -v).collect();
    let mono = scan(&tone, &tone, RATE).unwrap();
    let wide = scan(&tone, &flipped, RATE).unwrap();
    assert!(mono.width_db(0..mono.len(), 20.0, 20_000.0) < -60.0);
    assert!(wide.width_db(0..wide.len(), 20.0, 20_000.0) > 60.0);
}

#[test]
fn a_part_in_its_own_band_is_heard_and_a_covered_one_is_not() {
    let lead = sine(700.0, 0.2);
    let loud_same = sine(720.0, 0.9);
    let bass = sine(50.0, 0.9);
    let map = |x: &[f32]| scan(x, x, RATE).unwrap();
    let part = map(&lead);
    let all = 0..part.len();
    let clear = presence(&part, &map(&bass), all.clone(), 200.0, 6.0).unwrap();
    assert!(clear.heard > 0.95, "{clear:?}");
    assert!(clear.over_rest_db > 10.0, "{clear:?}");
    let covered = presence(&part, &map(&loud_same), all.clone(), 200.0, 6.0).unwrap();
    assert!(covered.heard < 0.1, "{covered:?}");
    assert!((covered.over_rest_db + 13.0).abs() < 1.0, "{covered:?}");
    let silence = vec![0.0; RATE as usize];
    assert_eq!(presence(&map(&silence), &part, all, 200.0, 6.0), None);
}

#[test]
fn levels_follow_gain_and_ranges_are_cut_to_the_audio() {
    let quiet = scan(&sine(440.0, 0.1), &sine(440.0, 0.1), RATE).unwrap();
    let loud = scan(&sine(440.0, 0.2), &sine(440.0, 0.2), RATE).unwrap();
    let all = quiet.frames(0.0, f64::INFINITY);
    assert_eq!(all, 0..quiet.len());
    let step = loud.level_db(all.clone(), 200.0, 1_000.0) - quiet.level_db(all, 200.0, 1_000.0);
    assert!((step - 6.02).abs() < 0.05, "{step}");
    assert!(quiet.frames(5.0, 9.0).is_empty());
}

#[test]
fn dips_measure_a_chain_that_ducks_under_hits() {
    let before = sine(200.0, 0.5);
    let window = RATE as usize / 10;
    // Every tenth of a second in ten goes down 6 dB more than the rest.
    let after: Vec<f32> = before
        .iter()
        .enumerate()
        .map(|(i, v)| {
            v * if (i / window).is_multiple_of(5) {
                0.25
            } else {
                0.5
            }
        })
        .collect();
    let dips = gain_dips(&before, &after, RATE).unwrap();
    assert!((dips.usual_db + 6.0).abs() < 0.3, "{dips:?}");
    assert!((dips.dip_db - 6.0).abs() < 0.3, "{dips:?}");
    assert_eq!(gain_dips(&[0.0; 4_000], &[0.0; 4_000], RATE), None);
}
