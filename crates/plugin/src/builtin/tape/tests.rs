use super::config::*;
use super::layout::transfer_curve;
use super::tape::factory;
use crate::builtin::test_support::*;
use crate::param::ParamId;

const FRAMES: usize = 24_000;
const TAIL: usize = 12_000;

/// Saturation only: no wobble, bump, roll-off or bias.
fn clean() -> Rig {
    let mut rig = Rig::new(&factory());
    for (id, value) in [
        (WOW, 0.0),
        (FLUTTER, 0.0),
        (BUMP, 0.0),
        (ROLL_OFF, ROLL_OFF_RANGE.1),
        (BIAS, 0.0),
    ] {
        rig.set(id, value);
    }
    rig
}

#[test]
fn silence_stays_silent_until_hiss_is_turned_up() {
    let mut rig = Rig::new(&factory());
    rig.set(DRIVE, DRIVE_RANGE.1);
    rig.set(BIAS, BIAS_RANGE.1);
    let quiet = rig.mono(&vec![0.0; FRAMES]);
    assert!(quiet.iter().all(|sample| *sample == 0.0), "tape is noisy");
    rig.set(HISS, 1.0);
    let hiss = rig.mono(&vec![0.0; FRAMES]);
    assert_finite(&hiss);
    let level = db(rms(&hiss[TAIL..]));
    assert!(level > -60.0 && level < -36.0, "hiss at {level} dBFS");
    let [left, right] = rig.run(&vec![0.0; FRAMES], &vec![0.0; FRAMES]);
    assert_ne!(left, right, "hiss should differ per channel");
}

#[test]
fn quiet_input_gains_by_the_drive() {
    let mut rig = clean();
    rig.set(DRIVE, 6.0);
    let input = sine(1_000.0, 0.01, FRAMES);
    let output = rig.mono(&input);
    let gain = gain_db(&input[TAIL..], &output[TAIL..]);
    assert!((gain - 6.0).abs() < 0.2, "gain {gain} dB");
}

#[test]
fn loud_input_saturates_under_full_scale() {
    let mut rig = clean();
    rig.set(DRIVE, 18.0);
    let output = rig.mono(&sine(200.0, 1.0, FRAMES));
    assert_finite(&output);
    // The tanh stops at 1; the roll-off filter's ringing adds a little.
    assert!(peak(&output[TAIL..]) <= 1.2, "{}", peak(&output));
    let tail = &output[TAIL..];
    let third = tone_power(tail, 600.0) / tone_power(tail, 200.0);
    assert!(third > 1.0e-3, "no saturation: {third}");
}

#[test]
fn bias_adds_even_harmonics() {
    let second = |bias: f64| {
        let mut rig = clean();
        rig.set(DRIVE, 12.0);
        rig.set(BIAS, bias);
        let output = rig.mono(&sine(200.0, 0.5, FRAMES));
        let tail = &output[TAIL..];
        tone_power(tail, 400.0) / tone_power(tail, 200.0)
    };
    let (straight, biased) = (second(0.0), second(1.0));
    assert!(
        biased > 100.0 * straight.max(1.0e-12),
        "{straight} vs {biased}"
    );
}

#[test]
fn the_dry_path_is_delayed_by_the_reported_latency() {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 0.0);
    let latency = rig.latency() as usize;
    assert_eq!(latency, 192);
    let output = rig.mono(&impulse(10, 1_024));
    assert!((output[10 + latency] - 1.0).abs() < 1.0e-6);
    let rest: f32 = output.iter().map(|sample| sample.abs()).sum::<f32>() - 1.0;
    assert!(rest.abs() < 1.0e-5, "{rest}");
}

#[test]
fn wow_and_flutter_move_the_pitch() {
    let render = |wow: f64, flutter: f64| {
        let mut rig = clean();
        rig.set(DRIVE, 0.0);
        rig.set(WOW, wow);
        rig.set(FLUTTER, flutter);
        rig.mono(&sine(1_000.0, 0.1, FRAMES * 2))
    };
    let steady = render(0.0, 0.0);
    for (wow, flutter) in [(1.0, 0.0), (0.0, 1.0)] {
        let moved = render(wow, flutter);
        let change: f32 = steady
            .iter()
            .zip(&moved)
            .map(|(a, b)| (a - b).abs())
            .sum::<f32>()
            / steady.len() as f32;
        assert!(change > 1.0e-3, "wow {wow} flutter {flutter}: {change}");
    }
}

#[test]
fn head_bump_lifts_the_lows_and_roll_off_cuts_the_highs() {
    let level = |freq: f32, id: u32, value: f64| {
        let mut rig = clean();
        rig.set(DRIVE, 0.0);
        rig.set(id, value);
        let input = sine(freq, 0.01, FRAMES);
        let output = rig.mono(&input);
        gain_db(&input[TAIL..], &output[TAIL..])
    };
    // The shelf's corner is at Bump freq (80 Hz): well below it is the full lift.
    assert!(level(30.0, BUMP, 6.0) > 4.5);
    assert!(level(15_000.0, ROLL_OFF, 3_000.0) < -18.0);
}

#[test]
fn output_gain_and_finite_on_noise() {
    let mut rig = clean();
    rig.set(DRIVE, 0.0);
    rig.set(OUTPUT, -6.0);
    let input = sine(1_000.0, 0.01, FRAMES);
    let output = rig.mono(&input);
    assert!((gain_db(&input[TAIL..], &output[TAIL..]) + 6.0).abs() < 0.2);
    assert_finite(&rig.mono(&noise(1.0, FRAMES, 3)));
}

#[test]
fn the_transfer_curve_is_monotonic_and_centred() {
    let value = |id: ParamId| match id.0 {
        DRIVE => 18.0,
        BIAS => 0.0,
        _ => 0.0,
    };
    let points = transfer_curve(&value);
    assert_eq!(points.len(), CURVE_POINTS);
    assert!(points.windows(2).all(|pair| pair[1][1] >= pair[0][1]));
    assert!(
        points
            .iter()
            .all(|[x, y]| (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y))
    );
    let middle = points[CURVE_POINTS / 2][1];
    assert!((middle - 0.5).abs() < 0.05, "{middle}");
}
