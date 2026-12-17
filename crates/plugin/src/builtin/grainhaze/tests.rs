use super::config::*;
use super::grainhaze::{GrainHaze, factory, snap};
use crate::builtin::effect::Effect;
use crate::builtin::test_support::*;
use crate::processor::TransportInfo;

const SECOND: usize = SAMPLE_RATE as usize;
/// Measurements skip the first quarter second, while the buffer fills.
const SETTLED: usize = SECOND / 4;

fn rig(params: &[(u32, f64)]) -> Rig {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    rig
}

/// Fully wet, forward, unpitched grains with no feedback.
const PLAIN: [(u32, f64); 5] = [
    (MIX, 1.0),
    (REVERSE, 0.0),
    (RANDOM_PITCH, 0.0),
    (FEEDBACK, 0.0),
    (STEREO, 0.0),
];

fn plain(extra: &[(u32, f64)]) -> Rig {
    let mut params = PLAIN.to_vec();
    params.extend_from_slice(extra);
    rig(&params)
}

/// A grain's pitch offset in semitones, from its read rate.
fn semitones(step: f64) -> f64 {
    f64::from(OCTAVE) * step.abs().log2()
}

/// Whether `semitones` is a whole step of the scale, to rounding error.
fn on_scale(steps: &[i32], semitones: f64) -> bool {
    (semitones - semitones.round()).abs() < 1.0e-9 && in_scale(steps, semitones.round())
}

fn in_scale(steps: &[i32], semitones: f64) -> bool {
    semitones.fract() == 0.0 && steps.contains(&(semitones as i32).rem_euclid(OCTAVE))
}

#[test]
fn mix_zero_is_transparent() {
    let mut rig = rig(&[(MIX, 0.0), (FEEDBACK, 0.9), (RANDOM_PITCH, 12.0)]);
    let left = noise(0.8, SECOND, 3);
    let right = noise(0.8, SECOND, 4);
    let [out_left, out_right] = rig.run(&left, &right);
    assert_eq!(out_left, left);
    assert_eq!(out_right, right);
}

#[test]
fn freeze_holds_the_buffer_after_the_input_stops() {
    let settings = [(BUFFER, BUFFER_RANGE.0), (SPREAD, 50.0)];
    let tone = sine(440.0, 0.5, SECOND);
    let silence = vec![0.0; SECOND];
    let tail = SECOND - SECOND / 4;

    let mut frozen = plain(&settings);
    frozen.mono(&tone);
    frozen.change(FREEZE, 1.0);
    let held = frozen.mono(&silence);
    assert_finite(&held);
    let held_rms = rms(&held[tail..]);
    assert!(held_rms > 0.05, "frozen tail rms {held_rms}");

    let mut free = plain(&settings);
    free.mono(&tone);
    let faded = free.mono(&silence);
    let faded_rms = rms(&faded[tail..]);
    assert!(faded_rms < 1.0e-6, "unfrozen tail rms {faded_rms}");
}

#[test]
fn pitch_up_an_octave_doubles_the_frequency() {
    let input = sine(440.0, 0.5, SECOND);
    let mut rig = plain(&[(PITCH, 12.0), (SPREAD, 20.0)]);
    let output = rig.mono(&input);
    let settled = &output[SETTLED..];
    let octave = tone_power(settled, 880.0);
    let root = tone_power(settled, 440.0);
    assert!(octave > root * 10.0, "880 Hz {octave}, 440 Hz {root}");
    let peak = peak_frequency(settled, 880.0, 50);
    let cents = 1_200.0 * (peak / 880.0).log2();
    // Grains restart at random phases, which smears the line by a few
    // hertz; the octave still stands far above the input pitch.
    assert!(cents.abs() < 25.0, "peak {peak} Hz");
}

#[test]
fn snap_lands_on_the_scale() {
    let scales = [
        (SCALE_MAJOR, MAJOR_STEPS),
        (SCALE_MINOR, MINOR_STEPS),
        (SCALE_PENTATONIC, PENTATONIC_STEPS),
        (SCALE_CHROMATIC, CHROMATIC_STEPS),
    ];
    for step in -480..=480 {
        let semitones = f64::from(step) * 0.05;
        assert_eq!(snap(SCALE_OFF, semitones), semitones);
        for (scale, steps) in scales {
            let snapped = snap(scale, semitones);
            assert!(
                in_scale(steps, snapped),
                "{scale}: {semitones} to {snapped}"
            );
            // Never further than the widest gap in the scale.
            assert!(
                (snapped - semitones).abs() <= 1.5,
                "{semitones} to {snapped}"
            );
        }
        assert!((snap(SCALE_CHROMATIC, semitones) - semitones).abs() <= 0.5);
    }
}

#[test]
fn scale_lock_snaps_random_pitches() {
    let mut haze = GrainHaze::new();
    haze.set_param(RANDOM_PITCH, 12.0);
    haze.set_param(PITCH, 0.4);
    haze.set_param(SCALE, SCALE_MINOR as f64);
    haze.set_param(DENSITY, 100.0);
    haze.prepare(f64::from(SAMPLE_RATE), BLOCK);
    let input = noise(0.5, SECOND, 8);
    let mut seen = 0;
    let mut off_scale = 0;
    for chunk in input.chunks(BLOCK) {
        let (mut left, mut right) = (vec![0.0; chunk.len()], vec![0.0; chunk.len()]);
        haze.render(
            [chunk, chunk],
            [&mut left, &mut right],
            &TransportInfo::default(),
        );
        for grain in haze.grains.iter().filter(|grain| grain.active) {
            seen += 1;
            if !on_scale(MINOR_STEPS, semitones(grain.step)) {
                off_scale += 1;
            }
        }
    }
    assert!(seen > 1_000, "{seen} grains seen");
    assert_eq!(off_scale, 0);

    haze.set_param(SCALE, SCALE_OFF as f64);
    haze.reset();
    let chunk = &input[..BLOCK];
    let (mut left, mut right) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
    haze.render(
        [chunk, chunk],
        [&mut left, &mut right],
        &TransportInfo::default(),
    );
    assert!(
        haze.grains
            .iter()
            .any(|grain| grain.active && !on_scale(CHROMATIC_STEPS, semitones(grain.step))),
        "off keeps unsnapped pitches"
    );
}

#[test]
fn renders_repeat_exactly() {
    let settings = [
        (RANDOM_PITCH, 7.0),
        (SCALE, SCALE_PENTATONIC as f64),
        (REVERSE, 0.5),
        (FEEDBACK, 0.6),
        (STEREO, 1.0),
        (MIX, 0.7),
    ];
    let left = noise(0.5, SECOND, 11);
    let right = noise(0.5, SECOND, 12);
    let first = rig(&settings).run(&left, &right);
    let mut second = rig(&settings);
    assert_eq!(second.run(&left, &right), first);
    second.reset();
    assert_eq!(second.run(&left, &right), first);
}

#[test]
fn silence_stays_silent_and_finite() {
    for freeze in [0.0, 1.0] {
        let mut rig = rig(&[
            (FEEDBACK, FEEDBACK_RANGE.1),
            (RANDOM_PITCH, 24.0),
            (PITCH, -24.0),
            (REVERSE, 0.5),
            (SIZE, SIZE_RANGE.0),
            (DENSITY, DENSITY_RANGE.1),
            (MIX, 1.0),
            (FREEZE, freeze),
        ]);
        let silence = vec![0.0; SECOND];
        let [left, right] = rig.run(&silence, &silence);
        assert_finite(&left);
        assert_finite(&right);
        assert_eq!(peak(&left).max(peak(&right)), 0.0);
    }
}

#[test]
fn heavy_feedback_stays_bounded() {
    let mut rig = rig(&[
        (FEEDBACK, FEEDBACK_RANGE.1),
        (DENSITY, DENSITY_RANGE.1),
        (SIZE, SIZE_RANGE.1),
        (MIX, 1.0),
    ]);
    let input = noise(1.0, 4 * SECOND, 21);
    let output = rig.mono(&input);
    assert_finite(&output);
    assert!(peak(&output) < 8.0, "peak {}", peak(&output));
}
