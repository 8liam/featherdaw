use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{DRUMS_ID, FM_ID, KICK_ID, SAMPLER_ID, TRIOSC_ID, sample_blob, sample_name};
use crate::{
    Event, EventKind, NoteEvent, ParamId, PluginError, ProcessBlock, ProcessSetup, Processor,
    ProcessorConfig, ProcessorId, ProcessorInstance, ProcessorKind, Registry, StateBlob,
};

const RATE: u32 = 48_000;
const BLOCK: usize = 256;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: BLOCK,
};

fn instrument(id: &str) -> ProcessorInstance {
    let config = ProcessorConfig::new(ProcessorId::new(id));
    Registry::with_builtins()
        .instantiate(&config, &SETUP)
        .expect(id)
}

fn note(key: u8) -> NoteEvent {
    NoteEvent {
        key,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

fn param(instance: &ProcessorInstance, name: &str) -> ParamId {
    instance
        .controller
        .params()
        .iter()
        .find(|param| param.name == name)
        .expect(name)
        .id
}

fn set(instance: &mut ProcessorInstance, name: &str, value: f64) {
    let id = param(instance, name);
    assert_no_alloc(|| instance.processor.set_param(id, value));
}

pub(super) fn render(
    processor: &mut dyn Processor,
    frames: usize,
    events: &[Event],
) -> [Vec<f32>; 2] {
    assert!(processor.realtime_safe());
    let mut result = [vec![f32::NAN; frames], vec![f32::NAN; frames]];
    let [left, right] = &mut result;
    let silence = [0.0; BLOCK];
    let mut local = Vec::with_capacity(events.len());
    for start in (0..frames).step_by(BLOCK) {
        let end = (start + BLOCK).min(frames);
        local.clear();
        local.extend(events.iter().filter_map(|event| {
            let offset = event.offset as usize;
            (start..end).contains(&offset).then(|| Event {
                offset: (offset - start) as u32,
                kind: event.kind,
            })
        }));
        let mut block = ProcessBlock {
            frames: end - start,
            inputs: [&silence[..end - start]; 2],
            outputs: [&mut left[start..end], &mut right[start..end]],
            sidechain: None,
            events: &local,
            transport: Default::default(),
        };
        assert_no_alloc(|| processor.process(&mut block));
    }
    result
}

fn frames(seconds: f64) -> usize {
    (seconds * f64::from(RATE)) as usize
}

fn on(key: u8, offset: u32) -> Event {
    Event {
        offset,
        kind: EventKind::NoteOn(note(key)),
    }
}

fn level(audio: &[Vec<f32>; 2]) -> (f64, f64) {
    let (peak, squares) =
        audio
            .iter()
            .flatten()
            .fold((0.0_f64, 0.0), |(peak, squares), &sample| {
                assert!(sample.is_finite(), "non-finite sample");
                let sample = f64::from(sample);
                (peak.max(sample.abs()), squares + sample * sample)
            });
    (peak, (squares / (2 * audio[0].len()) as f64).sqrt())
}

fn pitch(samples: &[f32]) -> f64 {
    let crossings: Vec<_> = samples
        .windows(2)
        .enumerate()
        .filter_map(|(index, pair)| {
            let a = f64::from(pair[0]);
            let b = f64::from(pair[1]);
            (a < 0.0 && b >= 0.0).then(|| index as f64 - a / (b - a))
        })
        .collect();
    assert!(crossings.len() >= 4, "too few upward crossings");
    f64::from(RATE) * (crossings.len() - 1) as f64 / (crossings[crossings.len() - 1] - crossings[0])
}

fn assert_pitch(observed: f64, expected: f64) {
    assert!(
        (observed / expected - 1.0).abs() < 0.03,
        "expected {expected:.2} Hz, got {observed:.2} Hz"
    );
}

#[test]
fn factories_render_tuned_musical_defaults_without_allocating() {
    let registry = Registry::with_builtins();
    for (id, key, expected) in [
        (TRIOSC_ID, 69, 440.0),
        (KICK_ID, 69, 440.0),
        (DRUMS_ID, 36, 65.406),
        (SAMPLER_ID, 69, 440.0),
        (FM_ID, 69, 440.0),
    ] {
        assert!(
            registry
                .list_kind(ProcessorKind::Instrument)
                .any(|info| info.id.as_str() == id)
        );
        let mut instance = instrument(id);
        let audio = render(instance.processor.as_mut(), frames(0.32), &[on(key, 31)]);
        assert!(
            audio
                .iter()
                .all(|channel| channel[..31].iter().all(|&sample| sample == 0.0))
        );
        let (peak, rms) = level(&audio);
        assert!(
            (0.02..1.0).contains(&peak) && rms > 0.002,
            "{id}: peak {peak}, RMS {rms}"
        );
        let measured = pitch(&audio[0][frames(0.12)..frames(0.25)]);
        assert_pitch(measured, expected);
        println!("{id}: peak {peak:.5}, RMS {rms:.5}, pitch {measured:.2} Hz");
        assert_no_alloc(|| instance.processor.reset());
        assert_eq!(
            level(&render(instance.processor.as_mut(), BLOCK, &[])),
            (0.0, 0.0)
        );
    }
}

#[test]
fn tri_osc_waveforms_and_legato_glide_keep_pitch() {
    let mut synth = instrument(TRIOSC_ID);
    for (name, value) in [
        ("Osc 2 Level", 0.0),
        ("Osc 3 Level", 0.0),
        ("Cutoff", 20_000.0),
        ("Filter Envelope Amount", 0.0),
        ("Voice Mode", 2.0),
        ("Glide", 80.0),
    ] {
        set(&mut synth, name, value);
    }
    for wave in [0.0, 2.0] {
        assert_no_alloc(|| synth.processor.reset());
        set(&mut synth, "Osc 1 Wave", wave);
        let event = |time, kind| Event {
            offset: frames(time) as u32,
            kind,
        };
        let output = render(
            synth.processor.as_mut(),
            frames(0.65),
            &[
                on(69, 0),
                on(81, frames(0.15) as u32),
                event(0.36, EventKind::NoteOff(note(81))),
            ],
        );
        let left = &output[0];
        assert_pitch(pitch(&left[frames(0.06)..frames(0.13)]), 440.0);
        assert_pitch(pitch(&left[frames(0.25)..frames(0.34)]), 880.0);
        assert_pitch(pitch(&left[frames(0.47)..frames(0.62)]), 440.0);
        assert_eq!(output[0], output[1]);
    }
    set(&mut synth, "Osc 1 Pan", 0.45);
    set(&mut synth, "Unison Voices", 7.0);
    let output = render(synth.processor.as_mut(), frames(0.09), &[on(60, 0)]);
    assert_ne!(output[0], output[1]);
    assert!(level(&output).0 < 1.0);
}

#[test]
fn all_drum_voices_render_distinct_hits() {
    let mut kit = instrument(DRUMS_ID);
    let mut previous = Vec::new();
    for key in [36, 38, 39, 42, 46, 41, 45, 48, 37, 44] {
        assert_no_alloc(|| kit.processor.reset());
        let hit = render(kit.processor.as_mut(), frames(0.13), &[on(key, 0)]);
        let (peak, rms) = level(&hit);
        assert!(
            (0.02..1.0).contains(&peak) && rms > 0.002,
            "key {key}: peak {peak}, RMS {rms}"
        );
        assert!(
            !previous.contains(&hit[0]),
            "duplicate kit voice for key {key}"
        );
        let [left, _] = hit;
        previous.push(left);
    }
}

#[test]
fn sampler_restores_a_path_and_plays_a_bent_reverse_loop() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/packs/Instruments/Synth/Pluck - Glass [C4].wav");
    let blob = StateBlob(
        path.to_str()
            .expect("UTF-8 fixture path")
            .as_bytes()
            .to_vec(),
    );
    let mut config = ProcessorConfig::new(ProcessorId::new(SAMPLER_ID));
    config.state.blob = blob.clone();
    let registry = Registry::with_builtins();
    let mut instance = registry
        .instantiate(&config, &SETUP)
        .expect("custom sample");
    assert_eq!(instance.controller.save_blob(), Some(blob));
    for (name, value) in [
        ("Root Key (MIDI)", 60.0),
        ("Start Offset", 0.5),
        ("Loop", 1.0),
        ("Reverse", 1.0),
        ("Bend Range", 12.0),
        ("Pitch Bend", 1.0),
    ] {
        set(&mut instance, name, value);
    }
    let audio = render(instance.processor.as_mut(), frames(0.4), &[on(60, 0)]);
    assert_pitch(pitch(&audio[0][frames(0.03)..frames(0.1)]), 523.251);
    // The 285 ms loop runs at double speed, so it has wrapped by this window.
    assert!(
        audio[0][frames(0.31)..]
            .iter()
            .any(|sample| sample.abs() > 0.005)
    );

    config.state.blob = StateBlob(vec![0xff]);
    assert!(matches!(
        registry.instantiate(&config, &SETUP),
        Err(PluginError::InvalidState { .. })
    ));
    config.state.blob = StateBlob(b"no-such-sampler-fixture.wav".to_vec());
    assert!(matches!(
        registry.instantiate(&config, &SETUP),
        Err(PluginError::CreateFailed { .. })
    ));
}

#[test]
fn polyphonic_instruments_release_matching_note_ids_at_event_offsets() {
    for id in [TRIOSC_ID, FM_ID, SAMPLER_ID] {
        let mut instance = instrument(id);
        let attack = if id == SAMPLER_ID {
            "Attack"
        } else {
            "Amp Attack"
        };
        let release = if id == SAMPLER_ID {
            "Release"
        } else {
            "Amp Release"
        };
        set(&mut instance, attack, 1.0);
        set(&mut instance, release, 2.0);

        let a = NoteEvent {
            note_id: Some(1),
            ..note(60)
        };
        let b = NoteEvent {
            note_id: Some(2),
            ..note(60)
        };
        let events = [
            Event {
                offset: 0,
                kind: EventKind::NoteOn(a),
            },
            Event {
                offset: 111,
                kind: EventKind::NoteOn(b),
            },
            Event {
                offset: 1_009,
                kind: EventKind::NoteOff(a),
            },
            Event {
                offset: 2_001,
                kind: EventKind::AllNotesOff,
            },
        ];
        let output = render(instance.processor.as_mut(), 2_500, &events);
        assert!(
            output[0][1_200..2_000]
                .iter()
                .any(|sample| sample.abs() > 0.005),
            "{id}"
        );
        assert!(
            output[0][2_100..].iter().all(|sample| *sample == 0.0),
            "{id}"
        );
    }
}

fn sampler_audio(blob: StateBlob) -> Vec<f32> {
    let mut config = ProcessorConfig::new(ProcessorId::new(SAMPLER_ID));
    config.state.blob = blob;
    let mut instance = Registry::with_builtins()
        .instantiate(&config, &SETUP)
        .expect("sampler");
    render(instance.processor.as_mut(), frames(0.3), &[on(57, 0)])
        .into_iter()
        .next()
        .expect("left channel")
}

#[test]
fn sampler_plays_the_sample_a_pack_reference_names() {
    let packs = studio_library::packs::root().expect("packs root");
    let kick = packs.join("Drums/Kicks/Kick - Deep.wav");
    // A file inside the packs root is stored as a portable reference.
    let blob = sample_blob(&kick);
    assert_eq!(blob.0, b"pack:/Drums/Kicks/Kick - Deep.wav");
    assert_eq!(sample_name(&blob), "Kick - Deep.wav");
    assert_eq!(sample_name(&StateBlob::default()), "Lead - Soft [A3].wav");
    let by_reference = sampler_audio(blob);
    let by_path = sampler_audio(StateBlob(kick.to_string_lossy().as_bytes().to_vec()));
    let default = sampler_audio(StateBlob::default());
    assert!(by_reference.iter().any(|sample| sample.abs() > 0.01));
    assert_eq!(by_reference, by_path);
    assert_ne!(by_reference, default);
    // A file outside the packs root keeps its absolute path.
    let outside = std::env::temp_dir().join("elsewhere.wav");
    assert_eq!(
        sample_blob(&outside).0,
        outside.to_string_lossy().as_bytes()
    );
    let mut config = ProcessorConfig::new(ProcessorId::new(SAMPLER_ID));
    config.state.blob = StateBlob(b"pack:/Missing/none.wav".to_vec());
    assert!(matches!(
        Registry::with_builtins().instantiate(&config, &SETUP),
        Err(PluginError::CreateFailed { .. })
    ));
}

fn bend(value: f32, offset: u32) -> Event {
    Event {
        offset,
        kind: EventKind::PitchBend { channel: 0, value },
    }
}

#[test]
fn pitch_bend_moves_built_in_instruments_two_semitones() {
    let up = 440.0 * 2.0_f64.powf(2.0 / 12.0);
    let down = 440.0 * 2.0_f64.powf(-2.0 / 12.0);
    for id in [super::SYNTH_ID, TRIOSC_ID, FM_ID] {
        let mut instance = instrument(id);
        if id == FM_ID {
            set(&mut instance, "FM Depth", 0.0);
        }
        let processor = instance.processor.as_mut();
        let window = frames(0.05)..frames(0.15);
        let audio = render(processor, frames(0.2), &[bend(1.0, 0), on(69, 0)]);
        assert_pitch(pitch(&audio[0][window.clone()]), up);
        processor.reset();
        let audio = render(processor, frames(0.2), &[on(69, 0), bend(-1.0, 10)]);
        assert_pitch(pitch(&audio[0][window]), down);
    }
}

#[test]
fn live_pitch_bend_adds_to_the_sampler_bend_parameter() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/packs/Instruments/Synth/Pluck - Glass [C4].wav");
    let mut config = ProcessorConfig::new(ProcessorId::new(SAMPLER_ID));
    config.state.blob = StateBlob(path.to_str().expect("UTF-8").as_bytes().to_vec());
    let mut instance = Registry::with_builtins()
        .instantiate(&config, &SETUP)
        .expect("sampler");
    set(&mut instance, "Root Key (MIDI)", 60.0);
    set(&mut instance, "Bend Range", 2.0);
    let audio = render(
        instance.processor.as_mut(),
        frames(0.12),
        &[bend(1.0, 0), on(60, 0)],
    );
    assert_pitch(pitch(&audio[0][frames(0.03)..frames(0.1)]), 293.665);
}

#[test]
fn midi_pitch_bend_bytes_map_to_the_unit_range() {
    use crate::{pitch_bend_from_midi, pitch_bend_to_midi};

    assert_eq!(pitch_bend_from_midi(0x00, 0x40), 0.0);
    assert_eq!(pitch_bend_from_midi(0x00, 0x00), -1.0);
    assert_eq!(pitch_bend_from_midi(0x7F, 0x7F), 1.0);
    assert_eq!(pitch_bend_to_midi(0.0), [0x00, 0x40]);
    assert_eq!(pitch_bend_to_midi(-1.0), [0x00, 0x00]);
    assert_eq!(pitch_bend_to_midi(1.0), [0x7F, 0x7F]);
    for value in [-0.75_f32, -0.1, 0.33, 0.9] {
        let [lsb, msb] = pitch_bend_to_midi(value);
        assert!((pitch_bend_from_midi(lsb, msb) - value).abs() < 1e-3);
    }
}

/// Upward zero crossings of `samples`.
fn crossings(samples: &[f32]) -> usize {
    samples
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
        .count()
}

/// A clean Tri Osc sine on A4 with the pitch envelope set to `amount`
/// semitones over `decay_ms`, rendered for `seconds`.
fn tri_osc_sweep(amount: f64, decay_ms: f64, curve: f64, seconds: f64) -> Vec<f32> {
    let mut synth = instrument(TRIOSC_ID);
    for (name, value) in [
        ("Osc 1 Wave", 0.0),
        ("Osc 2 Level", 0.0),
        ("Osc 3 Level", 0.0),
        ("Cutoff", 20_000.0),
        ("Filter Envelope Amount", 0.0),
        ("Amp Attack", 0.5),
        ("Amp Sustain", 1.0),
        ("Pitch Env Amount", amount),
        ("Pitch Env Decay", decay_ms),
        ("Pitch Env Curve", curve),
    ] {
        set(&mut synth, name, value);
    }
    let [left, _] = render(synth.processor.as_mut(), frames(seconds), &[on(69, 0)]);
    left
}

#[test]
fn tri_osc_pitch_envelope_sweeps_down_to_the_note() {
    // A straight fall from +24 st over 100 ms: the pitch starts at four times
    // the note, and the sweep holds (4 - 1) / ln 4 times the note's cycles.
    let left = tri_osc_sweep(24.0, 100.0, 0.0, 0.3);
    assert_pitch(pitch(&left[..frames(0.003)]), 440.0 * 4.0);
    let expected = 440.0 * 0.1 * 3.0 / 4.0_f64.ln();
    let counted = crossings(&left[..frames(0.1)]) as f64;
    assert!(
        (counted - expected).abs() <= 2.0,
        "{counted} crossings in the sweep, expected {expected:.1}"
    );
    assert_pitch(pitch(&left[frames(0.12)..frames(0.3)]), 440.0);

    // A steeper curve leaves the high pitch sooner, so the same sweep holds
    // fewer cycles.
    let steep = tri_osc_sweep(24.0, 100.0, 1.0, 0.3);
    assert!(crossings(&steep[..frames(0.1)]) < crossings(&left[..frames(0.1)]) - 10);

    // A downward sweep starts an octave low: over its first 30 ms (0.15 of
    // the decay) the pitch averages 2^0.075 times A3.
    let down = tri_osc_sweep(-12.0, 200.0, 0.0, 0.3);
    assert_pitch(pitch(&down[..frames(0.03)]), 220.0 * 0.075_f64.exp2());
}

#[test]
fn tri_osc_zap_pluck_sweeps_three_octaves_in_forty_milliseconds() {
    let left = tri_osc_sweep(36.0, 40.0, 0.5, 0.2);
    // Within the first millisecond the pitch is close to eight times A4.
    let start = pitch(&left[..frames(0.0015)]);
    assert!(start > 440.0 * 6.0, "starts high: {start:.0} Hz");
    assert_pitch(pitch(&left[frames(0.05)..frames(0.2)]), 440.0);
}
