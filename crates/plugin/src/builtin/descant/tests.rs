#![allow(clippy::panic, reason = "test")]

use super::config::*;
use super::descant::factory;
use crate::builtin::test_support::*;
use crate::config::HARMONY_VOICES;
use crate::processor::{Event, EventKind, NoteEvent, ProcessBlock};
use crate::registry::{HarmonyReading, ProcessorFactory, Readout};
use crate::state::ProcessorState;

const SECOND: usize = SAMPLE_RATE as usize;
const A4: f64 = 440.0;
/// Frames skipped before measuring: detection, glide and latency.
const SETTLED: usize = SECOND / 2;

/// The id of voice `index`'s parameter at `offset`.
fn voice(index: usize, offset: u32) -> u32 {
    VOICE_BASE + index as u32 * VOICE_STRIDE + offset
}

/// Voice 1 alone, centered at unity, with the lead muted.
fn solo(params: &[(u32, f64)]) -> Rig {
    let mut all = vec![
        (LEAD_LEVEL, LEVEL_RANGE.0),
        (voice(0, LEVEL), 0.0),
        (voice(0, PAN), 0.0),
    ];
    all.extend_from_slice(params);
    Rig::with_state(&factory(), &all)
}

fn tone(freq: f64, frames: usize) -> Vec<f32> {
    sine(freq as f32, 0.5, frames)
}

fn cents(got: f64, want: f64) -> f64 {
    1_200.0 * (got / want).log2()
}

/// A voice-like tone: harmonics under a formant at `formant` Hz.
fn vowel(freq: f64, formant: f64, frames: usize) -> Vec<f32> {
    let mut out = vec![0.0; frames];
    for harmonic in 1..=(6_000.0 / freq) as usize {
        let at = freq * harmonic as f64;
        let amp = 0.3 * (-((at - formant) / 400.0).powi(2)).exp() + 0.01;
        for (sum, sample) in out.iter_mut().zip(sine(at as f32, amp as f32, frames)) {
            *sum += sample;
        }
    }
    out
}

/// The power-weighted mean frequency of the harmonics of `freq`.
fn centroid(samples: &[f32], freq: f64) -> f64 {
    let (mut sum, mut total) = (0.0, 0.0);
    for harmonic in 1..=(5_000.0 / freq) as usize {
        let at = freq * harmonic as f64;
        let power = tone_power(samples, at);
        sum += at * power;
        total += power;
    }
    sum / total
}

fn play(rig: &mut Rig, key: u8, on: bool) {
    let note = NoteEvent {
        key,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    };
    let events = [Event {
        offset: 0,
        kind: if on {
            EventKind::NoteOn(note)
        } else {
            EventKind::NoteOff(note)
        },
    }];
    rig.processor.process(&mut ProcessBlock {
        frames: 0,
        inputs: [&[], &[]],
        outputs: [&mut [], &mut []],
        sidechain: None,
        events: &events,
        transport: Default::default(),
    });
}

#[test]
fn four_semitones_above_a4_is_554_hz() {
    for keep in [0.0, 1.0] {
        let mut rig = solo(&[
            (voice(0, MODE), 1.0),
            (voice(0, SEMITONES), 4.0),
            (voice(0, KEEP_FORMANTS), keep),
        ]);
        let output = rig.mono(&tone(A4, SECOND * 2));
        let got = peak_frequency(&output[SETTLED..], 554.37, 100);
        assert!((got / 554.37 - 1.0).abs() < 0.01, "{got} Hz, keep {keep}");
        // The original pitch is not in the voice.
        let voice = tone_power(&output[SETTLED..], 554.37);
        assert!(tone_power(&output[SETTLED..], A4) < voice * 1.0e-3);
    }
}

#[test]
fn a_shifted_tone_keeps_a_steady_level() {
    // The taps are locked to the period, so their crossfade does not beat.
    for (freq, semitones) in [(A4, 4.0), (220.0, 7.0), (180.0, -5.0)] {
        let mut rig = solo(&[(voice(0, MODE), 1.0), (voice(0, SEMITONES), semitones)]);
        let input = tone(freq, SECOND * 2);
        let output = rig.mono(&input);
        let levels: Vec<f32> = output[SETTLED..]
            .as_chunks::<960>()
            .0
            .iter()
            .map(|chunk| rms(chunk))
            .collect();
        let loudest = levels.iter().copied().fold(0.0, f32::max);
        let quietest = levels.iter().copied().fold(f32::MAX, f32::min);
        assert!(
            db(loudest) - db(quietest) < 1.5,
            "{freq} Hz: {} to {} dB",
            db(quietest),
            db(loudest)
        );
        // Nor does the formant stage make it quieter.
        assert!(gain_db(&input, &output[SETTLED..]).abs() < 1.5, "{freq} Hz");
    }
}

#[test]
fn scale_degrees_follow_the_key() {
    // A third above in C major: C to E, then D to F.
    for (lead, want) in [(261.63, 329.63), (293.66, 349.23)] {
        let mut rig = solo(&[]);
        let output = rig.mono(&tone(lead, SECOND * 2));
        let got = peak_frequency(&output[SETTLED..], want, 100);
        assert!(cents(got, want).abs() < 5.0, "{lead} Hz gave {got} Hz");
    }
}

#[test]
fn held_notes_set_the_pitches() {
    let mut rig = solo(&[
        (SOURCE, 1.0),
        (voice(1, ON), 1.0),
        (voice(1, LEVEL), 0.0),
        (voice(1, PAN), 0.0),
    ]);
    let input = tone(A4, SECOND);
    let silent = rig.mono(&input);
    assert!(peak(&silent) < 1.0e-4, "sings without a note");
    // C5 and E5 over an A4 lead.
    play(&mut rig, 72, true);
    play(&mut rig, 76, true);
    let output = rig.mono(&input);
    for want in [523.25, 659.26] {
        let got = peak_frequency(&output[SETTLED..], want, 60);
        assert!(cents(got, want).abs() < 5.0, "{got} Hz for {want}");
        assert!(tone_power(&output[SETTLED..], want) > 100.0);
    }
    play(&mut rig, 72, false);
    play(&mut rig, 76, false);
    let released = rig.mono(&input);
    assert!(peak(&released[SETTLED..]) < 1.0e-3, "sings after release");
}

#[test]
fn correction_pulls_the_lead_and_the_chord_with_it() {
    let sharp = A4 * 2.0_f64.powf(40.0 / 1_200.0);
    for (amount, left_over) in [(0.0, 40.0), (0.5, 20.0), (1.0, 0.0)] {
        let mut rig = Rig::with_state(&factory(), &[(voice(0, ON), 0.0), (CORRECTION, amount)]);
        let output = rig.mono(&tone(sharp, SECOND * 2));
        let got = cents(peak_frequency(&output[SETTLED..], A4, 80), A4);
        assert!((got - left_over).abs() < 4.0, "{amount}: {got} cents");
        let mut rig = solo(&[
            (CORRECTION, amount),
            (voice(0, MODE), 1.0),
            (voice(0, SEMITONES), 12.0),
        ]);
        let output = rig.mono(&tone(sharp, SECOND * 2));
        let got = cents(peak_frequency(&output[SETTLED..], A4 * 2.0, 80), A4 * 2.0);
        assert!((got - left_over).abs() < 4.0, "voice {amount}: {got} cents");
    }
}

#[test]
fn an_uncorrected_lead_is_only_delayed_by_the_reported_latency() {
    let mut rig = Rig::with_state(&factory(), &[(voice(0, ON), 0.0)]);
    let latency = rig.latency() as usize;
    assert!(latency > 0);
    let input = noise(0.5, SECOND / 2, 7);
    let output = rig.mono(&input);
    for (want, got) in input.iter().zip(&output[latency..]) {
        assert!((want - got).abs() < 1.0e-6);
    }
    // No setting moves it.
    rig.change(voice(0, ON), 1.0);
    rig.change(voice(0, KEEP_FORMANTS), 0.0);
    rig.change(CORRECTION, 1.0);
    assert_eq!(rig.latency() as usize, latency);
}

#[test]
fn kept_formants_stay_and_shifted_ones_move() {
    let input = vowel(200.0, 1_200.0, SECOND * 2);
    let heard = centroid(&input[SETTLED..], 200.0);
    let sung = 200.0 * 2.0_f64.powf(7.0 / 12.0);
    let at = |keep: f64, formant: f64| {
        let mut rig = solo(&[
            (voice(0, MODE), 1.0),
            (voice(0, SEMITONES), 7.0),
            (voice(0, KEEP_FORMANTS), keep),
            (voice(0, FORMANT), formant),
        ]);
        let output = rig.mono(&input);
        assert_finite(&output);
        assert!(peak(&output) < 4.0, "peak {}", peak(&output));
        centroid(&output[SETTLED..], sung)
    };
    let kept = at(1.0, 0.0);
    let followed = at(0.0, 0.0);
    let lowered = at(1.0, -5.0);
    assert!((kept / heard - 1.0).abs() < 0.12, "{heard} became {kept}");
    assert!(followed > kept * 1.25, "{followed} against {kept}");
    assert!(lowered < kept * 0.9, "{lowered} against {kept}");
}

#[test]
fn detune_and_delay_move_one_voice() {
    let mut rig = solo(&[
        (voice(0, MODE), 1.0),
        (voice(0, SEMITONES), 0.0),
        (voice(0, DETUNE), 20.0),
    ]);
    let output = rig.mono(&tone(A4, SECOND * 2));
    let got = cents(peak_frequency(&output[SETTLED..], A4, 60), A4);
    assert!((got - 20.0).abs() < 2.0, "{got} cents");

    let start = |delay: f64| {
        let mut rig = solo(&[
            (voice(0, MODE), 1.0),
            (voice(0, SEMITONES), 0.0),
            (voice(0, DELAY), delay),
        ]);
        let mut input = vec![0.0; SECOND / 4];
        input.extend(tone(A4, SECOND / 2));
        let output = rig.mono(&input);
        output
            .iter()
            .position(|sample| sample.abs() > 0.1)
            .expect("sounds") as f64
    };
    let moved = (start(50.0) - start(0.0)) / f64::from(SAMPLE_RATE) * 1_000.0;
    assert!((moved - 50.0).abs() < 2.0, "{moved} ms");
}

#[test]
fn the_readout_shows_the_lead_and_the_open_voices() {
    let mut state = ProcessorState::default();
    for (id, value) in [(voice(0, MODE), 1.0), (voice(0, SEMITONES), 4.0)] {
        state.set_param(crate::ParamId(id), Some(value));
    }
    let instance = factory().create(&state).expect("creates");
    let controller = instance.controller;
    let read = || match controller.readout() {
        Some(Readout::Harmony(reading)) => reading,
        other => panic!("{other:?}"),
    };
    let silent = HarmonyReading {
        lead: None,
        voices: [None; HARMONY_VOICES],
    };
    assert_eq!(read(), silent);
    let mut rig = Rig::from_processor(instance.processor, SAMPLE_RATE);
    rig.mono(&tone(A4, SECOND));
    let reading = read();
    assert_eq!(reading.lead.map(|pitch| pitch.key), Some(69));
    let sung = reading.voices[0].expect("voice 1 sings");
    assert_eq!(sung.key, 73);
    assert!((sung.frequency - 554.37).abs() < 1.0, "{sung:?}");
    assert_eq!(reading.voices[1..], [None; HARMONY_VOICES - 1]);
    rig.mono(&vec![0.0; SECOND / 2]);
    assert_eq!(read(), silent);
}

#[test]
fn live_changes_on_four_voices_stay_finite_and_do_not_allocate() {
    let mut rig = Rig::new(&factory());
    for index in 0..HARMONY_VOICES {
        rig.change(voice(index, ON), 1.0);
    }
    let first = rig.mono(&sweep(80.0, 900.0, 0.5, SECOND));
    rig.change(SCALE, 5.0);
    rig.change(KEY, 9.0);
    rig.change(CORRECTION, 1.0);
    rig.change(GLIDE, 0.0);
    rig.change(voice(1, DELAY), 80.0);
    rig.change(voice(2, KEEP_FORMANTS), 0.0);
    rig.change(voice(3, FORMANT), -12.0);
    let second = rig.mono(&noise(0.5, SECOND, 3));
    rig.change(SOURCE, 1.0);
    let third = rig.mono(&sweep(900.0, 80.0, 0.5, SECOND));
    for output in [&first, &second, &third] {
        assert_finite(output);
        assert!(peak(output) < 6.0, "peak {}", peak(output));
    }
}

#[test]
fn the_block_size_does_not_change_the_sound() {
    let input = vowel(220.0, 900.0, SECOND / 2);
    let whole = Rig::new(&factory()).mono(&input);
    let mut rig = Rig::new(&factory());
    let pieces: Vec<f32> = input.chunks(77).flat_map(|part| rig.mono(part)).collect();
    for (a, b) in whole.iter().zip(&pieces) {
        assert!((a - b).abs() < 1.0e-4, "{a} against {b}");
    }
}
