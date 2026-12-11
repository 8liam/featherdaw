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
            }),
        })
        .collect();
    let out = render(&mut synth, &events);
    assert!(out.iter().all(|sample| sample.is_finite()));
    synth.reset();
    assert_eq!(peak(&render(&mut synth, &[])), 0.0);
}
