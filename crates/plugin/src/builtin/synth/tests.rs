use assert_no_alloc::{AllocDisabler, assert_no_alloc};

use super::config::*;
use super::synth::Synth;
use crate::config::CHANNELS;
use crate::param::ParamId;
use crate::processor::{Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, Processor};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const FRAMES: usize = 256;

fn note(offset: u32, on: bool) -> Event {
    let note = NoteEvent {
        key: 60,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    };
    Event {
        offset,
        kind: if on {
            EventKind::NoteOn(note)
        } else {
            EventKind::NoteOff(note)
        },
    }
}

fn synth() -> Synth {
    let mut synth = Synth::new();
    synth.prepare(&ProcessSetup {
        sample_rate: 48_000,
        max_block_frames: FRAMES,
    });
    synth
}

/// Renders one block and returns the left channel.
fn render(synth: &mut Synth, events: &[Event]) -> Vec<f32> {
    let silence = [0.0_f32; FRAMES];
    let mut left = vec![1.0_f32; FRAMES];
    let mut right = vec![1.0_f32; FRAMES];
    assert_no_alloc(|| {
        let mut block = ProcessBlock {
            frames: FRAMES,
            inputs: [&silence; CHANNELS],
            outputs: [&mut left, &mut right],
            sidechain: None,
            events,
            transport: Default::default(),
        };
        synth.process(&mut block);
    });
    assert_eq!(left, right);
    left
}

fn peak(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0, |peak, sample| peak.max(sample.abs()))
}

#[test]
fn notes_start_on_their_frame_and_overwrite_the_output() {
    let mut synth = synth();
    let out = render(&mut synth, &[note(100, true)]);
    assert!(out[..100].iter().all(|sample| *sample == 0.0));
    assert!(peak(&out[100..]) > 0.01);
}

#[test]
fn released_notes_fall_silent() {
    let mut synth = synth();
    synth.set_param(ParamId(RELEASE), 1.0);
    render(&mut synth, &[note(0, true)]);
    let out = render(&mut synth, &[note(0, false)]);
    assert!(peak(&out[FRAMES / 2..]) == 0.0);
}

#[test]
fn param_events_apply_mid_block() {
    let mut quiet = synth();
    let mut loud = synth();
    let gain = Event {
        offset: 0,
        kind: EventKind::Param {
            id: ParamId(GAIN),
            value: GAIN_RANGE.1,
        },
    };
    let soft = render(&mut quiet, &[note(0, true)]);
    let hard = render(&mut loud, &[note(0, true), gain]);
    assert!(peak(&hard) > peak(&soft) * 2.0);
}

#[test]
fn more_notes_than_voices_steal() {
    let mut synth = synth();
    let events: Vec<Event> = (0..VOICES as u8 * 2)
        .map(|index| Event {
            offset: u32::from(index),
            kind: EventKind::NoteOn(NoteEvent {
                key: 40 + index,
                velocity: 0.5,
                channel: 0,
                note_id: None,
                glide: Default::default(),
                fine_pitch: 0.0,
            }),
        })
        .collect();
    let out = render(&mut synth, &events);
    assert!(out.iter().all(|sample| sample.is_finite()));
    synth.reset();
    assert_eq!(peak(&render(&mut synth, &[])), 0.0);
}

mod glide {
    use crate::builtin::instrument::hz;
    use crate::builtin::probe::*;
    use crate::{Event, EventKind, NoteEvent, NoteGlide, ProcessorInstance, TransportInfo};

    use super::super::config::SYNTH_ID;

    /// A sine with the filter open and full sustain, so pitch reads cleanly.
    fn sine() -> ProcessorInstance {
        let mut synth = instance(SYNTH_ID);
        set(&mut synth, "Wave", 2.0);
        set(&mut synth, "Sustain", 1.0);
        set(&mut synth, "Cutoff", 20_000.0);
        set(&mut synth, "Resonance", 0.0);
        synth
    }

    fn gliding(key: u8, frame: usize, glide: NoteGlide) -> Event {
        Event {
            offset: frame as u32,
            kind: EventKind::NoteOn(NoteEvent { glide, ..note(key) }),
        }
    }

    fn play(synth: &mut ProcessorInstance, seconds: f64, events: &[Event]) -> Vec<f32> {
        let audio = render(synth, frames(seconds), events, TransportInfo::default());
        assert_clean(&audio);
        let [left, _] = audio;
        left
    }

    fn at(audio: &[f32], from: f64, to: f64) -> &[f32] {
        &audio[frames(from)..frames(to)]
    }

    #[test]
    fn a_portamento_note_starts_at_the_previous_key_and_arrives() {
        let mut synth = sine();
        let glide = NoteGlide::Portamento {
            from: 57,
            frames: frames(0.4) as u32,
        };
        let audio = play(&mut synth, 0.8, &[gliding(69, 0, glide)]);
        // Even in log frequency: half way is 6 semitones up.
        assert_pitch(pitch(at(&audio, 0.18, 0.22), hz(63.0)), hz(63.0), 40.0);
        assert_pitch(pitch(at(&audio, 0.5, 0.75), 440.0), 440.0, 5.0);
    }

    #[test]
    fn a_slide_bends_the_sounding_voice_instead_of_adding_one() {
        let mut synth = sine();
        let glide = NoteGlide::Slide {
            frames: frames(0.05) as u32,
        };
        let events = [
            on(57, 0),
            gliding(69, frames(0.3), glide),
            off(69, frames(0.4)),
        ];
        let audio = play(&mut synth, 0.8, &events);
        assert_pitch(pitch(at(&audio, 0.1, 0.28), 220.0), 220.0, 5.0);
        // One voice at the new key: the slide's own note off ends nothing.
        assert_pitch(pitch(at(&audio, 0.5, 0.75), 440.0), 440.0, 5.0);
    }
}
