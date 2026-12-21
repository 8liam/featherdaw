use super::config::*;
use super::tuner::{factory, note_name};
use crate::builtin::test_support::*;
use crate::processor::{ProcessSetup, Processor};
use crate::registry::{Controller, PitchReading, ProcessorFactory, Readout};
use crate::state::ProcessorState;

const SECOND: usize = SAMPLE_RATE as usize;

/// Feeds `input` through a fresh tuner with `reference` and returns the
/// output and the reading after it.
fn listen(input: &[f32], reference: f64) -> (Vec<f32>, Option<PitchReading>) {
    let instance = factory()
        .create(&ProcessorState::default())
        .expect("tuner creates");
    let controller: Box<dyn Controller> = instance.controller;
    let mut processor: Box<dyn Processor> = instance.processor;
    processor.prepare(&ProcessSetup {
        sample_rate: SAMPLE_RATE,
        max_block_frames: BLOCK,
    });
    let mut rig = Rig::with_processor(processor);
    rig.change(REFERENCE, reference);
    let output = rig.mono(input);
    let readout = controller.readout();
    assert!(
        matches!(readout, Some(Readout::Pitch(_))),
        "a tuner always has a pitch readout"
    );
    let reading = match readout {
        Some(Readout::Pitch(reading)) => reading,
        Some(Readout::Gain(_)) | None => None,
    };
    (output, reading)
}

#[test]
fn hears_a440_within_a_cent() {
    let (output, reading) = listen(&sine(440.0, 0.5, SECOND), REFERENCE_DEFAULT);
    let reading = reading.expect("a pitch");
    assert_eq!(reading.key, 69);
    assert_eq!(note_name(reading.key), "A4");
    assert!(reading.cents.abs() < 1.0, "{} cents", reading.cents);
    assert!(
        (reading.frequency - 440.0).abs() < 0.25,
        "{} Hz",
        reading.frequency
    );
    assert_eq!(output, sine(440.0, 0.5, SECOND));
}

#[test]
fn reads_cents_off_a_detuned_note() {
    // A3 25 cents sharp.
    let frequency = 220.0 * 2.0_f32.powf(25.0 / 1_200.0);
    let (_, reading) = listen(&sine(frequency, 0.5, SECOND), REFERENCE_DEFAULT);
    let reading = reading.expect("a pitch");
    assert_eq!(reading.key, 57);
    assert!(
        (reading.cents - 25.0).abs() < 1.0,
        "{} cents",
        reading.cents
    );
}

#[test]
fn follows_the_reference() {
    // 440 Hz against A4 = 442 Hz is about 7.85 cents flat.
    let (_, reading) = listen(&sine(440.0, 0.5, SECOND), 442.0);
    let reading = reading.expect("a pitch");
    assert_eq!(reading.key, 69);
    assert!(
        (reading.cents + 7.85).abs() < 1.0,
        "{} cents",
        reading.cents
    );
}

#[test]
fn hears_a_low_string() {
    // E1, near the bottom of the range.
    let (_, reading) = listen(&sine(41.2 * 2.0, 0.5, SECOND), REFERENCE_DEFAULT);
    let reading = reading.expect("a pitch");
    assert_eq!(note_name(reading.key), "E2");
    assert!(reading.cents.abs() < 2.0, "{} cents", reading.cents);
}

#[test]
fn silence_and_noise_have_no_pitch() {
    assert_eq!(listen(&vec![0.0; SECOND], REFERENCE_DEFAULT).1, None);
    assert_eq!(listen(&noise(0.5, SECOND, 7), REFERENCE_DEFAULT).1, None);
}

#[test]
fn names_notes_across_octaves() {
    assert_eq!(note_name(0), "C-1");
    assert_eq!(note_name(60), "C4");
    assert_eq!(note_name(61), "C#4");
    assert_eq!(note_name(127), "G9");
}
