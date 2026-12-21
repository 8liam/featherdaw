use super::config::*;
use super::pitch_corrector::{factory, scale_mask};
use crate::builtin::dsp::PitchDetector;
use crate::builtin::test_support::*;
use crate::processor::{EventKind, NoteEvent, ProcessSetup, Processor};
use crate::registry::{Controller, CorrectionReading, ProcessorFactory, Readout};
use crate::state::ProcessorState;

const SECOND: usize = SAMPLE_RATE as usize;
/// Scale indices in `SCALES`.
const CHROMATIC: f64 = 0.0;
const MAJOR: f64 = 1.0;
/// Key index of C.
const C: f64 = 0.0;
/// Key index of A.
const A: f64 = 9.0;
/// Range index of the soprano preset.
const SOPRANO: f64 = 4.0;
/// Most frames low latency mode may delay the signal at 48 kHz: 10 ms.
const LOW_LATENCY_BUDGET: u32 = 480;
/// How close a corrected tone must land, in cents.
const TOLERANCE: f64 = 3.0;

/// `frequency` moved by `cents`.
fn detune(frequency: f64, cents: f64) -> f64 {
    frequency * 2.0_f64.powf(cents / 1_200.0)
}

/// The output of a fresh corrector set up by `params`, fed a sine.
fn corrected(params: &[(u32, f64)], frequency: f64, frames: usize) -> Vec<f32> {
    let mut rig = Rig::new(&factory());
    for (id, value) in params {
        rig.set(*id, *value);
    }
    rig.mono(&sine(frequency as f32, 0.5, frames))
}

/// The median pitch a YIN detector hears in `samples`. Between the
/// shifter's crossfades the tone sits exactly on its pitch; the median
/// skips the short crossfades.
fn pitch_of(samples: &[f32]) -> f64 {
    let mut detector = PitchDetector::default();
    detector.allocate(f64::from(SAMPLE_RATE), DETECT_HOP);
    let mut found = Vec::new();
    for sample in samples {
        if detector.push(*sample)
            && let Some(pitch) = detector.latest()
        {
            found.push(pitch.frequency);
        }
    }
    assert!(!found.is_empty(), "no pitch heard");
    found.sort_by(f64::total_cmp);
    found[found.len() / 2]
}

/// The mean frequency of `samples` from its rising zero crossings.
fn mean_frequency(samples: &[f32]) -> f64 {
    let crossings: Vec<f64> = samples
        .windows(2)
        .enumerate()
        .filter(|(_, pair)| pair[0] < 0.0 && pair[1] >= 0.0)
        .map(|(index, pair)| index as f64 + f64::from(pair[0] / (pair[0] - pair[1])))
        .collect();
    assert!(crossings.len() > 2, "no tone heard");
    let span = crossings[crossings.len() - 1] - crossings[0];
    (crossings.len() - 1) as f64 * f64::from(SAMPLE_RATE) / span
}

/// Cents between `got` and `want`.
fn cents(got: f64, want: f64) -> f64 {
    1_200.0 * (got / want).log2()
}

#[test]
fn snaps_a_detuned_sine_to_the_nearest_note() {
    let input = detune(440.0, 30.0);
    for keep in [0.0, 1.0] {
        let output = corrected(
            &[(SCALE, CHROMATIC), (SPEED, 0.0), (KEEP_FORMANTS, keep)],
            input,
            SECOND,
        );
        let got = pitch_of(&output[SECOND / 2..]);
        assert!(
            cents(got, 440.0).abs() < TOLERANCE,
            "{got} Hz, formants {keep}"
        );
    }
}

#[test]
fn the_scale_picks_the_note() {
    // C#4 + 10 cents is nearer D4 than C4 and C# is not in C major.
    let input = detune(277.18, 10.0);
    let output = corrected(&[(KEY, C), (SCALE, MAJOR), (SPEED, 0.0)], input, SECOND);
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(cents(got, 293.66).abs() < TOLERANCE, "{got} Hz");
    // In D major (C# allowed) the same input lands on C#4.
    let output = corrected(&[(KEY, 2.0), (SCALE, MAJOR), (SPEED, 0.0)], input, SECOND);
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(cents(got, 277.18).abs() < TOLERANCE, "{got} Hz");
}

#[test]
fn slow_speed_takes_time_to_arrive() {
    let input = detune(440.0, 40.0);
    let output = corrected(&[(SPEED, 400.0), (KEEP_FORMANTS, 0.0)], input, SECOND * 2);
    let early = pitch_of(&output[..SECOND / 4]);
    let late = pitch_of(&output[SECOND * 3 / 2..]);
    assert!(cents(early, 440.0) > 15.0, "early {early} Hz");
    assert!(cents(late, 440.0).abs() < TOLERANCE, "late {late} Hz");
}

#[test]
fn zero_mix_passes_the_dry_signal_after_the_latency() {
    let mut rig = Rig::new(&factory());
    rig.set(MIX, 0.0);
    let latency = rig.latency() as usize;
    let input = sine(300.0, 0.5, SECOND / 2);
    let output = rig.mono(&input);
    for (want, got) in input.iter().zip(&output[latency..]) {
        assert!((want - got).abs() < 1.0e-6);
    }
}

#[test]
fn the_latency_follows_the_formant_switch() {
    let mut rig = Rig::new(&factory());
    let with = rig.latency();
    rig.change(KEEP_FORMANTS, 0.0);
    let without = rig.latency();
    assert_eq!(without as usize, SECOND * 40 / 1_000 / 2);
    assert!(with > without);
}

#[test]
fn live_changes_do_not_allocate_and_stay_finite() {
    let mut rig = Rig::new(&factory());
    let first = rig.mono(&sweep(100.0, 800.0, 0.5, SECOND / 2));
    rig.change(KEY, 7.0);
    rig.change(SCALE, 6.0);
    rig.change(HUMANIZE, 1.0);
    rig.change(KEEP_FORMANTS, 0.0);
    rig.change(SPEED, 0.0);
    rig.change(LOW_LATENCY, 1.0);
    rig.change(RANGE, 3.0);
    rig.change(SCALE, CUSTOM_SCALE as f64);
    rig.change(NOTE_FIRST + 4, 0.0);
    let second = rig.mono(&sweep(800.0, 100.0, 0.5, SECOND / 2));
    assert_finite(&first);
    assert_finite(&second);
    assert!(peak(&second) < 1.5);
}

#[test]
fn pulls_450_hz_to_a440_in_a_major() {
    for (low, keep) in [(0.0, 1.0), (0.0, 0.0), (1.0, 1.0), (1.0, 0.0)] {
        let output = corrected(
            &[
                (KEY, A),
                (SCALE, MAJOR),
                (SPEED, 0.0),
                (LOW_LATENCY, low),
                (KEEP_FORMANTS, keep),
            ],
            450.0,
            SECOND,
        );
        // The mean frequency counts any phase slip at the crossfades.
        let got = mean_frequency(&output[SECOND / 2..]);
        assert!(
            cents(got, 440.0).abs() < TOLERANCE,
            "{got} Hz, low latency {low}, formants {keep}"
        );
    }
}

#[test]
fn modes_and_the_custom_scale_choose_the_notes() {
    const D: usize = 2;
    const DORIAN: usize = 7;
    const LOCRIAN: usize = 11;
    let dorian = scale_mask(D, DORIAN, [false; 12]);
    // D dorian is the white keys.
    assert_eq!(
        dorian,
        [
            true, false, true, false, true, true, false, true, false, true, false, true
        ]
    );
    let locrian = scale_mask(11, LOCRIAN, [false; 12]);
    assert_eq!(locrian, dorian, "B locrian is the white keys too");
    let mut notes = [false; 12];
    notes[4] = true;
    assert_eq!(scale_mask(D, CUSTOM_SCALE, notes), notes);
    assert_eq!(SCALES[CUSTOM_SCALE].label, "Custom");
}

#[test]
fn the_custom_scale_snaps_to_the_enabled_notes_only() {
    // Only G is on: A4 + 30 cents lands on G4, two semitones down.
    let mut params = vec![
        (SCALE, CUSTOM_SCALE as f64),
        (SPEED, 0.0),
        (KEEP_FORMANTS, 0.0),
    ];
    for note in 0..12 {
        params.push((NOTE_FIRST + note, if note == 7 { 1.0 } else { 0.0 }));
    }
    let output = corrected(&params, detune(440.0, 30.0), SECOND);
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(cents(got, 392.0).abs() < TOLERANCE, "{got} Hz");
}

#[test]
fn no_enabled_note_passes_the_pitch_through() {
    let mut params = vec![
        (SCALE, CUSTOM_SCALE as f64),
        (SPEED, 0.0),
        (KEEP_FORMANTS, 0.0),
    ];
    for note in 0..12 {
        params.push((NOTE_FIRST + note, 0.0));
    }
    let input = detune(440.0, 30.0);
    let output = corrected(&params, input, SECOND);
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(cents(got, input).abs() < TOLERANCE, "{got} Hz");
}

#[test]
fn low_latency_mode_stays_under_ten_milliseconds() {
    let mut rig = Rig::new(&factory());
    let normal = rig.latency();
    rig.change(LOW_LATENCY, 1.0);
    let low = rig.latency();
    assert!(low < LOW_LATENCY_BUDGET, "{low} frames with formants");
    // 8 ms half window plus a 256-frame formant frame, against 20 ms plus
    // 2048 frames.
    assert_eq!((low, normal), (448, 3_008));
    rig.change(KEEP_FORMANTS, 0.0);
    let bare = rig.latency();
    assert!(bare < low, "{bare} frames without formants");
    // The reported latency is the real one: a zero mix is the dry signal
    // exactly that late.
    rig.set(KEEP_FORMANTS, 1.0);
    rig.set(MIX, 0.0);
    let latency = rig.latency() as usize;
    assert_eq!(latency as u32, low);
    let input = sine(300.0, 0.5, SECOND / 4);
    let output = rig.mono(&input);
    for (want, got) in input.iter().zip(&output[latency..]) {
        assert!((want - got).abs() < 1.0e-6);
    }
}

#[test]
fn a_voice_range_ignores_pitches_below_it() {
    // A 110 Hz tone under the soprano range is not corrected toward A2.
    let input = detune(110.0, 30.0);
    let output = corrected(
        &[(RANGE, SOPRANO), (SPEED, 0.0), (KEEP_FORMANTS, 0.0)],
        input,
        SECOND,
    );
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(cents(got, 110.0).abs() > 15.0, "{got} Hz was corrected");
}

/// The readout after feeding `input` through a fresh corrector.
fn reading_after(params: &[(u32, f64)], input: &[f32]) -> Option<CorrectionReading> {
    let instance = factory()
        .create(&ProcessorState::default())
        .expect("corrector creates");
    let controller: Box<dyn Controller> = instance.controller;
    let mut processor: Box<dyn Processor> = instance.processor;
    processor.prepare(&ProcessSetup {
        sample_rate: SAMPLE_RATE,
        max_block_frames: BLOCK,
    });
    let mut rig = Rig::with_processor(processor);
    for (id, value) in params {
        rig.change(*id, *value);
    }
    rig.mono(input);
    let readout = controller.readout();
    assert!(
        matches!(readout, Some(Readout::Correction(_))),
        "a corrector reports a correction, got {readout:?}"
    );
    match readout {
        Some(Readout::Correction(reading)) => reading,
        _ => None,
    }
}

#[test]
fn reports_the_heard_pitch_and_the_target_note() {
    let reading = reading_after(
        &[(KEY, A), (SCALE, MAJOR), (SPEED, 0.0)],
        &sine(450.0, 0.5, SECOND / 2),
    )
    .expect("a reading");
    assert_eq!(reading.input.key, 69);
    assert!((reading.input.cents - 38.9).abs() < 2.0, "{reading:?}");
    assert_eq!(reading.target, 69);
    assert!((reading.shift_cents + 38.9).abs() < 2.0, "{reading:?}");
    assert_eq!(reading_after(&[], &vec![0.0; SECOND / 2]), None);
}

/// MIDI target mode as a parameter value.
const MIDI: f64 = MIDI_TARGET as f64;
/// The pass-through fallback as a parameter value.
const PASS: f64 = PASS_THROUGH as f64;
/// MIDI keys of A4 and C5.
const A4: u8 = 69;
const C5: u8 = 72;
/// The frequency of C5.
const C5_HZ: f64 = 523.25;

fn note_event(key: u8) -> NoteEvent {
    NoteEvent {
        key,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

fn on(frame: usize, key: u8) -> (usize, EventKind) {
    (frame, EventKind::NoteOn(note_event(key)))
}

fn off(frame: usize, key: u8) -> (usize, EventKind) {
    (frame, EventKind::NoteOff(note_event(key)))
}

/// A fresh corrector in MIDI mode set up by `params`, fed a 450 Hz sine
/// with `events`.
fn midi_corrected(params: &[(u32, f64)], frames: usize, events: &[(usize, EventKind)]) -> Vec<f32> {
    let mut rig = Rig::new(&factory());
    rig.set(TARGET, MIDI);
    for (id, value) in params {
        rig.set(*id, *value);
    }
    rig.mono_events(&sine(450.0, 0.5, frames), events)
}

#[test]
fn midi_mode_moves_the_input_to_the_held_note() {
    let events = [on(0, A4), off(SECOND, A4), on(SECOND, C5)];
    let output = midi_corrected(&[(SPEED, 0.0), (KEEP_FORMANTS, 0.0)], SECOND * 2, &events);
    let a4 = pitch_of(&output[SECOND / 2..SECOND]);
    assert!(cents(a4, 440.0).abs() < TOLERANCE, "A4: {a4} Hz");
    let c5 = pitch_of(&output[SECOND * 3 / 2..]);
    assert!(cents(c5, C5_HZ).abs() < TOLERANCE, "C5: {c5} Hz");
}

#[test]
fn the_newest_held_note_wins_and_a_release_falls_back_to_the_older_one() {
    let events = [on(0, A4), on(SECOND / 2, C5), off(SECOND, C5)];
    let output = midi_corrected(
        &[(SPEED, 0.0), (KEEP_FORMANTS, 0.0)],
        SECOND * 3 / 2,
        &events,
    );
    let c5 = pitch_of(&output[SECOND * 3 / 4..SECOND]);
    assert!(cents(c5, C5_HZ).abs() < TOLERANCE, "C5: {c5} Hz");
    let a4 = pitch_of(&output[SECOND * 5 / 4..]);
    assert!(cents(a4, 440.0).abs() < TOLERANCE, "A4: {a4} Hz");
}

#[test]
fn midi_mode_without_a_note_falls_back_to_the_scale_or_passes_through() {
    // 450 Hz is nearest A4 in the chromatic scale.
    let output = midi_corrected(&[(SPEED, 0.0), (KEEP_FORMANTS, 0.0)], SECOND, &[]);
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(cents(got, 440.0).abs() < TOLERANCE, "scale: {got} Hz");
    let output = midi_corrected(
        &[(SPEED, 0.0), (KEEP_FORMANTS, 0.0), (FALLBACK, PASS)],
        SECOND,
        &[],
    );
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(
        cents(got, 450.0).abs() < TOLERANCE,
        "pass through: {got} Hz"
    );
    // A released note goes back to passing through.
    let events = [on(0, C5), off(SECOND / 2, C5)];
    let output = midi_corrected(
        &[(SPEED, 0.0), (KEEP_FORMANTS, 0.0), (FALLBACK, PASS)],
        SECOND * 3 / 2,
        &events,
    );
    let got = pitch_of(&output[SECOND..]);
    assert!(
        cents(got, 450.0).abs() < TOLERANCE,
        "after release: {got} Hz"
    );
}

#[test]
fn scale_mode_ignores_notes() {
    let events = [on(0, C5)];
    let mut rig = Rig::new(&factory());
    rig.set(SPEED, 0.0);
    rig.set(KEEP_FORMANTS, 0.0);
    let output = rig.mono_events(&sine(450.0, 0.5, SECOND), &events);
    let got = pitch_of(&output[SECOND / 2..]);
    assert!(cents(got, 440.0).abs() < TOLERANCE, "{got} Hz");
}

#[test]
fn the_corrector_accepts_notes_and_old_states_keep_scale_mode() {
    let instance = factory().create(&ProcessorState::default()).unwrap();
    assert!(instance.processor.accepts_notes());
    let params = instance.controller.params();
    let target = params.iter().find(|param| param.id.0 == TARGET).unwrap();
    assert_eq!(target.name, "Target");
    assert_eq!(target.default, TARGET_DEFAULT as f64);
    let fallback = params.iter().find(|param| param.id.0 == FALLBACK).unwrap();
    assert_eq!(fallback.name, "No note");
    // The new ids follow the note switches, so saved ids keep their meaning.
    assert_eq!(TARGET, NOTE_FIRST + 12);
}
