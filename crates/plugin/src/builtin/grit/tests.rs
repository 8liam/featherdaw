use super::config::*;
use super::grit::factory;
use super::layout::clip_curve;
use crate::builtin::dsp::db_to_lin;
use crate::builtin::test_support::*;
use crate::param::ParamId;
use crate::registry::{ProcessorFactory, Readout};
use crate::state::ProcessorState;

const FRAMES: usize = 24_000;
const TAIL: usize = 12_000;

/// No transient drive.
fn flat() -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(PUNCH, 0.0);
    rig
}

/// Silence, then a steady tone from `onset`.
fn burst(amp: f32, onset: usize) -> Vec<f32> {
    let mut signal = sine(220.0, amp, FRAMES);
    signal[..onset].fill(0.0);
    signal
}

#[test]
fn silence_stays_silent() {
    for shape in [SHAPE_SOFT, SHAPE_HARD, SHAPE_WARM] {
        let mut rig = Rig::new(&factory());
        rig.set(SHAPE, shape as f64);
        rig.set(DRIVE, DRIVE_RANGE.1);
        let output = rig.mono(&vec![0.0; FRAMES]);
        assert!(output.iter().all(|sample| *sample == 0.0), "{shape}");
    }
}

#[test]
fn quiet_input_gains_by_the_drive() {
    let mut rig = flat();
    rig.set(DRIVE, 12.0);
    let input = sine(1_000.0, 0.005, FRAMES);
    let output = rig.mono(&input);
    let gain = gain_db(&input[TAIL..], &output[TAIL..]);
    assert!((gain - 12.0).abs() < 0.1, "gain {gain} dB");
}

#[test]
fn the_ceiling_caps_a_hot_signal() {
    for shape in [SHAPE_SOFT, SHAPE_HARD, SHAPE_WARM] {
        let mut rig = flat();
        rig.set(SHAPE, shape as f64);
        rig.set(DRIVE, 18.0);
        rig.set(CEILING, -6.0);
        let output = rig.mono(&sine(220.0, 1.0, FRAMES));
        assert_finite(&output);
        let top = peak(&output[TAIL..]);
        // The DC blocker after the Warm curve shifts its halves a little.
        let slack = if shape == SHAPE_WARM {
            1.25
        } else {
            1.0 + 1.0e-5
        };
        assert!(top <= db_to_lin(-6.0) * slack, "{shape}: {top}");
        assert!(top >= db_to_lin(-6.0) * 0.6, "{shape}: {top}");
    }
}

#[test]
fn warm_clips_its_halves_unevenly() {
    let second = |shape: usize| {
        let mut rig = flat();
        rig.set(SHAPE, shape as f64);
        rig.set(DRIVE, 18.0);
        let output = rig.mono(&sine(200.0, 0.5, FRAMES));
        let tail = &output[TAIL..];
        tone_power(tail, 400.0) / tone_power(tail, 200.0)
    };
    assert!(second(SHAPE_WARM) > 100.0 * second(SHAPE_SOFT).max(1.0e-12));
}

#[test]
fn punch_drives_the_hit_and_leaves_the_body_alone() {
    let onset = 4_800;
    let render = |punch: f64| {
        let mut rig = Rig::new(&factory());
        rig.set(SHAPE, SHAPE_HARD as f64);
        rig.set(DRIVE, 12.0);
        rig.set(SENSITIVITY, 1.0);
        rig.set(PUNCH, punch);
        rig.mono(&burst(0.1, onset))
    };
    let (soft, hard) = (render(-12.0), render(12.0));
    let hit = |output: &[f32]| peak(&output[onset..onset + 96]);
    assert!(
        hit(&hard) > 3.0 * hit(&soft),
        "{} vs {}",
        hit(&hard),
        hit(&soft)
    );
    let body = gain_db(&soft[TAIL..], &hard[TAIL..]);
    assert!(body.abs() < 0.5, "body differs by {body} dB");
}

#[test]
fn mix_and_output_behave() {
    let mut rig = flat();
    rig.set(MIX, 0.0);
    rig.set(OUTPUT, -6.0);
    let input = noise(0.5, FRAMES, 8);
    let output = rig.mono(&input);
    let expected = db_to_lin(-6.0);
    assert!(
        input
            .iter()
            .zip(&output)
            .all(|(dry, out)| (dry * expected - out).abs() < 1.0e-6)
    );
}

#[test]
fn the_readout_reports_clipping_and_punch() {
    let instance = factory()
        .create(&ProcessorState::default())
        .expect("creates");
    let mut rig = Rig::from_processor(instance.processor, SAMPLE_RATE);
    rig.set(DRIVE, 18.0);
    rig.set(PUNCH, 12.0);
    rig.set(SENSITIVITY, 1.0);
    rig.mono(&burst(0.5, 4_800)[..4_800 + BLOCK]);
    let Some(Readout::Gain(readout)) = instance.controller.readout() else {
        unreachable!("grit always reports gain");
    };
    let clip = readout.meters[METER_CLIP].expect("clip meter");
    let punch = readout.meters[METER_PUNCH].expect("punch meter");
    assert_eq!((clip.label, punch.label), ("Clip", "Punch"));
    assert!(clip.db < -6.0, "clip {}", clip.db);
    assert!(punch.db > 3.0, "punch {}", punch.db);
    assert_eq!(readout.cycle, None);
}

#[test]
fn the_clip_curve_flattens_at_the_ceiling() {
    let value = |id: ParamId| match id.0 {
        DRIVE => 24.0,
        CEILING => -6.0,
        SHAPE => SHAPE_HARD as f64,
        _ => 0.0,
    };
    let points = clip_curve(&value);
    let top = 0.5 + 0.5 * db_to_lin(-6.0);
    assert!((points[CURVE_POINTS - 1][1] - top).abs() < 1.0e-4);
    assert!(points.windows(2).all(|pair| pair[1][1] >= pair[0][1]));
}
