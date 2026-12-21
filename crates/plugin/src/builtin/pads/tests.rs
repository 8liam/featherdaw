use std::path::Path;
use std::time::Instant;

use super::super::instrument_tests::render;
use super::*;
use crate::{Event, ProcessorConfig, Registry, StateBlob};

const RATE: u32 = 48_000;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: 256,
};

fn constant(level: f32, frames: usize) -> Sample {
    Sample {
        rate: f64::from(RATE),
        frames: vec![[level, level]; frames],
    }
}

/// Pad n holds one long sample at level 0.05 * (n + 1).
fn pads() -> Pads {
    let samples = (0..PAD_COUNT)
        .map(|pad| vec![constant(0.05 * (pad + 1) as f32, RATE as usize)])
        .collect();
    let mut pads = Pads::new(samples, BANK.descriptors());
    pads.prepare(&SETUP);
    pads
}

fn note(key: u8, velocity: f32) -> NoteEvent {
    NoteEvent {
        key,
        velocity,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

fn on(offset: u32, key: u8) -> Event {
    Event {
        offset,
        kind: EventKind::NoteOn(note(key, 1.0)),
    }
}

/// The level before the output soft clip.
fn level(sample: f32) -> f64 {
    let sample = f64::from(sample);
    sample / (1.0 - sample.abs())
}

fn pad_level(pad: usize) -> f64 {
    0.05 * (pad + 1) as f64 * 0.8 * 0.85
}

#[test]
fn keys_map_to_pads_and_can_move() {
    for pad in [0, 5, 15] {
        let mut pads = pads();
        let [left, _] = render(&mut pads, 1_000, &[on(0, 36 + pad as u8)]);
        assert!(
            (level(left[500]) - pad_level(pad)).abs() < 1e-3,
            "pad {pad}"
        );
    }
    let mut pads = pads();
    pads.set_param(pad_param(2, KEY), 72.0);
    let [left, _] = render(&mut pads, 1_000, &[on(0, 72)]);
    assert!((level(left[500]) - pad_level(2)).abs() < 1e-3);
    pads.reset();
    let [left, _] = render(&mut pads, 1_000, &[on(0, 38)]);
    assert!(left[500..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn a_choke_group_cuts_the_open_hat() {
    // Pads 3 and 4 share the hi-hat group by default.
    let mut pads = pads();
    assert_no_alloc::assert_no_alloc(|| {
        pads.set_param(ParamId(ONE_SHOT as u32), 1.0);
        pads.reset();
    });
    let [left, _] = render(&mut pads, 3_000, &[on(0, 40), on(1_000, 39)]);
    assert!((level(left[900]) - pad_level(4)).abs() < 1e-3);
    assert!((level(left[2_000]) - pad_level(3)).abs() < 1e-3);

    let mut pads = self::pads();
    pads.set_param(pad_param(4, CHOKE), 0.0);
    let [left, _] = render(&mut pads, 3_000, &[on(0, 40), on(1_000, 39)]);
    assert!((level(left[2_000]) - pad_level(3) - pad_level(4)).abs() < 2e-2);
}

#[test]
fn velocity_picks_the_layer_and_tune_and_pan_apply() {
    let mut samples: Vec<Vec<Sample>> = (0..PAD_COUNT).map(|_| Vec::new()).collect();
    samples[0] = vec![constant(0.2, 4_800), constant(0.6, 4_800)];
    let mut pads = Pads::new(samples, BANK.descriptors());
    pads.prepare(&SETUP);
    let soft = Event {
        offset: 0,
        kind: EventKind::NoteOn(note(36, 0.25)),
    };
    let [left, _] = render(&mut pads, 1_000, &[soft]);
    assert!((level(left[500]) - 0.2 * 0.25 * 0.8 * 0.85).abs() < 1e-3);
    pads.reset();
    let [left, _] = render(&mut pads, 1_000, &[on(0, 36)]);
    assert!((level(left[500]) - 0.6 * 0.8 * 0.85).abs() < 1e-3);

    pads.reset();
    pads.set_param(pad_param(0, TUNE), 12.0);
    pads.set_param(pad_param(0, PAN), 1.0);
    let [left, right] = render(&mut pads, 4_800, &[on(0, 36)]);
    assert_eq!(left[100], 0.0);
    assert!(right[2_300] > 0.0);
    assert!(right[2_500..].iter().all(|sample| *sample == 0.0));
}

#[test]
fn one_shot_ignores_note_off_until_turned_off() {
    let off = Event {
        offset: 500,
        kind: EventKind::NoteOff(note(36, 0.0)),
    };
    let mut pads = pads();
    let [left, _] = render(&mut pads, 20_000, &[on(0, 36), off]);
    assert!(left[19_000] > 0.0);

    let mut pads = self::pads();
    pads.set_param(ParamId(ONE_SHOT as u32), 0.0);
    let [left, _] = render(&mut pads, 20_000, &[on(0, 36), off]);
    assert_eq!(left[19_000], 0.0);
}

#[test]
fn stays_finite_with_every_voice() {
    let mut pads = pads();
    let events: Vec<Event> = (0..16)
        .map(|index| on(index * 32, 36 + index as u8))
        .collect();
    let seconds = 1;
    let [left, right] = render(&mut pads, RATE as usize * seconds, &events);
    assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn renders_every_voice_within_budget() {
    let mut pads = pads();
    let events: Vec<Event> = (0..16)
        .map(|index| on(index * 32, 36 + index as u8))
        .collect();
    let seconds = 1;
    let started = Instant::now();
    let [left, right] = render(&mut pads, RATE as usize * seconds, &events);
    let elapsed = started.elapsed().as_secs_f64();
    assert!(left.iter().chain(&right).all(|sample| sample.is_finite()));
    assert!(
        elapsed < seconds as f64,
        "rendered {seconds} s in {elapsed:.2} s"
    );
}

#[test]
fn kits_round_trip_through_the_blob() {
    let mut kit = PadKit::default();
    assert_eq!(kit.pads.len(), PAD_COUNT);
    assert_eq!(kit.pad_name(0).as_deref(), Some("Kick - Deep.wav"));
    let path = Path::new("/samples/snare.wav");
    kit.set_sample(1, None, path).unwrap();
    kit.set_sample(1, Some(1), path).unwrap();
    assert_eq!(kit.pads[1].layers.len(), 2);
    assert_eq!(kit.set_sample(1, Some(3), path), Err(PadError::Layer(3)));
    assert_eq!(
        kit.set_sample(PAD_COUNT, None, path),
        Err(PadError::Pad(PAD_COUNT))
    );
    assert_eq!(PadKit::from_blob(&kit.blob()), Some(kit.clone()));
    assert_eq!(
        PadKit::from_blob(&StateBlob::default()),
        Some(PadKit::default())
    );
    assert_eq!(PadKit::from_blob(&StateBlob(b"{".to_vec())), None);

    // A kit with a missing file still instantiates; that pad stays silent.
    let registry = Registry::with_builtins();
    let mut config = ProcessorConfig::new(ProcessorId::new(PADS_ID));
    config.state.blob = kit.blob();
    let mut instance = registry.instantiate(&config, &SETUP).expect("drum pads");
    assert_eq!(instance.controller.save_blob(), Some(kit.blob()));
    let [left, _] = render(instance.processor.as_mut(), 1_000, &[on(0, 37)]);
    assert!(left.iter().all(|sample| sample.is_finite()));
    config.state.blob = StateBlob::default();
    registry.instantiate(&config, &SETUP).expect("default kit");
}

#[test]
fn fine_pitch_plays_a_pad_half_a_semitone_up() {
    use crate::builtin::probe::{assert_half_semitone_up, detuned};
    let length = RATE as usize;
    let sine = || Sample {
        rate: f64::from(RATE),
        frames: (0..length)
            .map(|frame| {
                let value = (std::f64::consts::TAU * 440.0 * frame as f64 / f64::from(RATE)).sin();
                [value as f32 * 0.5; 2]
            })
            .collect(),
    };
    let play = |cents: f32| {
        let mut samples: Vec<Vec<Sample>> = (0..PAD_COUNT).map(|_| Vec::new()).collect();
        samples[0] = vec![sine()];
        let mut pads = Pads::new(samples, BANK.descriptors());
        pads.prepare(&SETUP);
        let event = Event {
            offset: 0,
            kind: EventKind::NoteOn(detuned(36, cents)),
        };
        let [left, _] = render(&mut pads, length / 2, &[event]);
        left[length / 8..].to_vec()
    };
    assert_half_semitone_up(&play(0.0), &play(50.0), 440.0);
}
