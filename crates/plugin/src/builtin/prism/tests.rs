use std::time::Instant;

use assert_no_alloc::assert_no_alloc;

use super::config::{FRAME_SIZE, PRISM_ID, TABLE_LABELS, USER_TABLE, WARP_LABELS};
use crate::builtin::{PrismWavetables, check_wavetable, set_wavetable, wavetable_name};
use crate::preset::factory_presets;
use crate::{
    Event, EventKind, NoteEvent, ParamId, PluginError, ProcessBlock, ProcessSetup, ProcessorConfig,
    ProcessorId, ProcessorInstance, Registry, StateBlob, TransportInfo,
};

pub(super) const RATE: u32 = 48_000;
const BLOCK: usize = 256;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: BLOCK,
};

pub(super) fn prism() -> ProcessorInstance {
    prism_with(StateBlob::default()).expect("prism")
}

fn prism_with(blob: StateBlob) -> Result<ProcessorInstance, PluginError> {
    let mut config = ProcessorConfig::new(ProcessorId::new(PRISM_ID));
    config.state.blob = blob;
    Registry::with_builtins().instantiate(&config, &SETUP)
}

pub(super) fn id(instance: &ProcessorInstance, name: &str) -> ParamId {
    instance
        .controller
        .params()
        .iter()
        .find(|param| param.name == name)
        .expect(name)
        .id
}

pub(super) fn set(instance: &mut ProcessorInstance, name: &str, value: f64) {
    let id = id(instance, name);
    assert_no_alloc(|| instance.processor.set_param(id, value));
}

pub(super) fn note(key: u8) -> NoteEvent {
    NoteEvent {
        key,
        velocity: 1.0,
        channel: 0,
        note_id: None,
        glide: Default::default(),
        fine_pitch: 0.0,
    }
}

pub(super) fn at(seconds: f64, kind: EventKind) -> Event {
    Event {
        offset: frames(seconds) as u32,
        kind,
    }
}

pub(super) fn on(key: u8, seconds: f64) -> Event {
    at(seconds, EventKind::NoteOn(note(key)))
}

pub(super) fn off(key: u8, seconds: f64) -> Event {
    at(seconds, EventKind::NoteOff(note(key)))
}

pub(super) fn frames(seconds: f64) -> usize {
    (seconds * f64::from(RATE)) as usize
}

/// Renders in blocks without allocating, with the transport advancing from `transport`.
pub(super) fn render_from(
    instance: &mut ProcessorInstance,
    length: usize,
    events: &[Event],
    mut transport: TransportInfo,
) -> [Vec<f32>; 2] {
    let processor = instance.processor.as_mut();
    assert!(processor.realtime_safe());
    let mut result = [vec![f32::NAN; length], vec![f32::NAN; length]];
    let [left, right] = &mut result;
    let silence = [0.0; BLOCK];
    let mut local = Vec::with_capacity(events.len());
    for start in (0..length).step_by(BLOCK) {
        let end = (start + BLOCK).min(length);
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
            transport,
        };
        assert_no_alloc(|| processor.process(&mut block));
        if transport.playing {
            transport.position_beats +=
                (end - start) as f64 * transport.tempo / 60.0 / f64::from(RATE);
        }
    }
    result
}

pub(super) fn render(
    instance: &mut ProcessorInstance,
    length: usize,
    events: &[Event],
) -> [Vec<f32>; 2] {
    render_from(instance, length, events, TransportInfo::default())
}

pub(super) fn peak(audio: &[Vec<f32>; 2]) -> f32 {
    audio.iter().flatten().fold(0.0, |peak, &sample| {
        assert!(sample.is_finite(), "non-finite sample");
        peak.max(sample.abs())
    })
}

pub(super) fn pitch(samples: &[f32]) -> f64 {
    let crossings: Vec<_> = samples
        .windows(2)
        .enumerate()
        .filter_map(|(index, pair)| {
            let (a, b) = (f64::from(pair[0]), f64::from(pair[1]));
            (a < 0.0 && b >= 0.0).then(|| index as f64 - a / (b - a))
        })
        .collect();
    assert!(crossings.len() >= 4, "too few upward crossings");
    f64::from(RATE) * (crossings.len() - 1) as f64 / (crossings[crossings.len() - 1] - crossings[0])
}

pub(super) fn assert_pitch(observed: f64, expected: f64) {
    assert!(
        (observed / expected - 1.0).abs() < 0.03,
        "expected {expected:.2} Hz, got {observed:.2} Hz"
    );
}

/// A clean sine patch, for pitch checks.
pub(super) fn sine(instance: &mut ProcessorInstance) {
    for (name, value) in [("A Position", 0.0), ("F1 On", 0.0), ("Mod 1 Amount", 0.0)] {
        set(instance, name, value);
    }
}

#[test]
fn the_default_patch_plays_in_tune_without_allocating() {
    let mut synth = prism();
    let audio = render(&mut synth, frames(0.3), &[on(69, 0.001)]);
    assert!(
        audio[0][..frames(0.001)]
            .iter()
            .all(|&sample| sample == 0.0)
    );
    let level = peak(&audio);
    assert!((0.02..1.0).contains(&level), "peak {level}");
    assert_pitch(pitch(&audio[0][frames(0.12)..frames(0.25)]), 440.0);
    assert_no_alloc(|| synth.processor.reset());
    assert_eq!(peak(&render(&mut synth, BLOCK, &[])), 0.0);
}

#[test]
fn every_table_and_warp_mode_is_finite_and_audible() {
    let mut synth = prism();
    set(&mut synth, "B On", 1.0);
    set(&mut synth, "B Level", 0.4);
    for (table, table_name) in TABLE_LABELS.iter().enumerate() {
        for (warp, warp_name) in WARP_LABELS.iter().enumerate() {
            assert_no_alloc(|| synth.processor.reset());
            for (name, value) in [
                ("A Table", table as f64),
                ("A Position", 0.5),
                ("A Warp Mode", warp as f64),
                ("A Warp", 0.7),
            ] {
                set(&mut synth, name, value);
            }
            let level = peak(&render(
                &mut synth,
                frames(0.05),
                &[on(48, 0.0), on(84, 0.0)],
            ));
            assert!(
                (0.005..1.0).contains(&level),
                "{table_name} / {warp_name}: peak {level}"
            );
        }
    }
}

#[test]
fn scanning_the_position_changes_the_timbre() {
    let mut synth = prism();
    sine(&mut synth);
    let start = render(&mut synth, frames(0.05), &[on(60, 0.0)]);
    synth.processor.reset();
    set(&mut synth, "A Position", 1.0);
    let end = render(&mut synth, frames(0.05), &[on(60, 0.0)]);
    assert_ne!(start[0], end[0]);
}

#[test]
fn unison_spreads_sixteen_voices_across_the_stereo_field() {
    let mut synth = prism();
    let mono = render(&mut synth, frames(0.05), &[on(60, 0.0)]);
    assert_eq!(mono[0], mono[1]);
    for (name, value) in [("A Unison", 16.0), ("A Spread", 1.0), ("A Detune", 0.5)] {
        set(&mut synth, name, value);
    }
    synth.processor.reset();
    let wide = render(&mut synth, frames(0.1), &[on(60, 0.0)]);
    assert_ne!(wide[0], wide[1]);
    assert!((0.02..1.0).contains(&peak(&wide)));
}

#[test]
fn sub_and_noise_sound_on_their_own() {
    let mut synth = prism();
    set(&mut synth, "A On", 0.0);
    assert_eq!(peak(&render(&mut synth, frames(0.05), &[on(60, 0.0)])), 0.0);
    for (switch, level) in [("Sub On", "Sub Level"), ("Noise On", "Noise Level")] {
        synth.processor.reset();
        set(&mut synth, "Sub On", 0.0);
        set(&mut synth, "Noise On", 0.0);
        set(&mut synth, switch, 1.0);
        set(&mut synth, level, 1.0);
        let audio = render(&mut synth, frames(0.05), &[on(60, 0.0)]);
        assert!(peak(&audio) > 0.01, "{switch}");
    }
}

#[test]
fn every_filter_type_and_routing_stays_finite() {
    let mut synth = prism();
    set(&mut synth, "F2 On", 1.0);
    for routing in [0.0, 1.0] {
        for kind in 0..5 {
            synth.processor.reset();
            for (name, value) in [
                ("Filter Routing", routing),
                ("F1 Type", f64::from(kind)),
                ("F1 Resonance", 1.0),
                ("F1 Drive", 1.0),
                ("F2 Type", f64::from(4 - kind)),
            ] {
                set(&mut synth, name, value);
            }
            let level = peak(&render(
                &mut synth,
                frames(0.1),
                &[on(36, 0.0), on(72, 0.0)],
            ));
            assert!((0.001..1.0).contains(&level), "type {kind}: {level}");
        }
    }
}

#[test]
fn tempo_synced_lfos_follow_the_song_position() {
    let mut synth = prism();
    sine(&mut synth);
    for (name, value) in [
        ("LFO 1 Sync", 1.0),
        ("LFO 1 Division", 6.0),
        ("LFO 1 Shape", 2.0),
        ("Mod 2 Source", 4.0),
        ("Mod 2 Destination", 3.0),
        ("Mod 2 Amount", 1.0),
    ] {
        set(&mut synth, name, value);
    }
    let playing = |position_beats| TransportInfo {
        playing: true,
        tempo: 120.0,
        position_beats,
        beats_per_bar: 4,
    };
    let mut take = |position| {
        synth.processor.reset();
        render_from(&mut synth, frames(0.05), &[on(60, 0.0)], playing(position))
    };
    let first = take(0.0);
    let again = take(0.0);
    let later = take(0.5);
    let next_bar = take(4.0);
    assert_eq!(first, again);
    assert_ne!(first[0], later[0]);
    assert_eq!(first, next_bar);
}

#[test]
fn the_mod_matrix_routes_sources_to_destinations() {
    let mut synth = prism();
    sine(&mut synth);
    let dry = render(&mut synth, frames(0.05), &[on(60, 0.0)]);
    // A Position, A Pitch, A Level, Amp, Pan, then repeats in other rows.
    let dests = [1.0, 3.0, 4.0, 15.0, 16.0, 3.0, 1.0, 4.0];
    for (slot, dest) in (1..=8).zip(dests) {
        synth.processor.reset();
        for row in 1..=8 {
            set(&mut synth, &format!("Mod {row} Amount"), 0.0);
        }
        set(&mut synth, &format!("Mod {slot} Source"), 8.0);
        set(&mut synth, &format!("Mod {slot} Destination"), dest);
        set(&mut synth, &format!("Mod {slot} Amount"), 0.8);
        let moved = render(&mut synth, frames(0.05), &[on(60, 0.0)]);
        assert_ne!(dry[0], moved[0], "slot {slot}");
    }
}

#[test]
fn legato_glides_and_falls_back_to_the_held_note() {
    let mut synth = prism();
    sine(&mut synth);
    set(&mut synth, "Voice Mode", 2.0);
    set(&mut synth, "Glide", 80.0);
    let audio = render(
        &mut synth,
        frames(0.65),
        &[on(69, 0.0), on(81, 0.15), off(81, 0.36)],
    );
    assert_pitch(pitch(&audio[0][frames(0.06)..frames(0.13)]), 440.0);
    assert_pitch(pitch(&audio[0][frames(0.25)..frames(0.34)]), 880.0);
    assert_pitch(pitch(&audio[0][frames(0.47)..frames(0.62)]), 440.0);
}

#[test]
fn pitch_bend_moves_two_semitones() {
    let mut synth = prism();
    sine(&mut synth);
    let bend = at(
        0.0,
        EventKind::PitchBend {
            channel: 0,
            value: 1.0,
        },
    );
    let audio = render(&mut synth, frames(0.2), &[bend, on(69, 0.0)]);
    assert_pitch(
        pitch(&audio[0][frames(0.05)..frames(0.15)]),
        440.0 * 2.0_f64.powf(2.0 / 12.0),
    );
}

#[test]
fn notes_release_by_id_and_all_notes_off_silences() {
    let mut synth = prism();
    set(&mut synth, "Amp Attack", 1.0);
    set(&mut synth, "Amp Release", 2.0);
    let a = NoteEvent {
        note_id: Some(1),
        ..note(60)
    };
    let b = NoteEvent {
        note_id: Some(2),
        ..note(60)
    };
    let event = |offset, kind| Event { offset, kind };
    let audio = render(
        &mut synth,
        2_500,
        &[
            event(0, EventKind::NoteOn(a)),
            event(111, EventKind::NoteOn(b)),
            event(1_009, EventKind::NoteOff(a)),
            event(2_001, EventKind::AllNotesOff),
        ],
    );
    assert!(
        audio[0][1_200..2_000]
            .iter()
            .any(|sample| sample.abs() > 0.005)
    );
    assert!(audio[0][2_100..].iter().all(|&sample| sample == 0.0));
}

#[test]
fn the_effect_chain_adds_a_tail() {
    let mut synth = prism();
    set(&mut synth, "Amp Release", 5.0);
    let events = [on(60, 0.0), off(60, 0.1)];
    let dry = render(&mut synth, frames(0.4), &events);
    assert!(dry[0][frames(0.2)..].iter().all(|&sample| sample == 0.0));
    for switch in ["Distortion On", "Chorus On", "Delay On", "Reverb On"] {
        set(&mut synth, switch, 1.0);
    }
    set(&mut synth, "Delay Sync", 0.0);
    set(&mut synth, "Delay Time", 150.0);
    synth.processor.reset();
    let wet = render(&mut synth, frames(0.4), &events);
    assert!(peak(&wet) < 1.0);
    assert!(
        wet[0][frames(0.2)..]
            .iter()
            .any(|sample| sample.abs() > 0.001)
    );
}

#[test]
fn parameters_have_sane_ranges_and_never_allocate() {
    let mut synth = prism();
    let params = synth.controller.params().to_vec();
    assert_eq!(params.len(), super::params::PARAM_COUNT);
    let mut names = std::collections::HashSet::new();
    for (index, param) in params.iter().enumerate() {
        assert_eq!(param.id.0 as usize, index);
        assert!(names.insert(param.name.clone()), "{} twice", param.name);
        assert!(param.min < param.max, "{}", param.name);
        assert!(
            (param.min..=param.max).contains(&param.default),
            "{}",
            param.name
        );
    }
    for value in [f64::NEG_INFINITY, f64::INFINITY, f64::NAN] {
        for param in &params {
            let id = param.id;
            assert_no_alloc(|| synth.processor.set_param(id, value));
        }
        // Keep the effects off so the extremes stay comparable.
        for switch in [
            "Distortion On",
            "Chorus On",
            "Delay On",
            "Reverb On",
            "Hyper On",
            "Flanger On",
            "Phaser On",
            "Compressor On",
            "EQ On",
            "FX Filter On",
        ] {
            set(&mut synth, switch, 0.0);
        }
        synth.processor.reset();
        peak(&render(&mut synth, frames(0.05), &[on(60, 0.0)]));
    }
    assert_no_alloc(|| synth.processor.set_param(ParamId(10_000), 1.0));
}

#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn a_dense_patch_renders_within_the_cpu_budget() {
    let mut synth = prism();
    for (name, value) in [
        ("A Unison", 16.0),
        ("B On", 1.0),
        ("B Unison", 16.0),
        ("A Warp Mode", 5.0),
        ("A Warp", 0.5),
        ("F2 On", 1.0),
        ("F2 Type", 4.0),
        ("Sub On", 1.0),
        ("Noise On", 1.0),
        ("Distortion On", 1.0),
        ("Chorus On", 1.0),
        ("Delay On", 1.0),
        ("Reverb On", 1.0),
        ("Mod 2 Source", 4.0),
        ("Mod 2 Destination", 1.0),
        ("Mod 2 Amount", 0.5),
    ] {
        set(&mut synth, name, value);
    }
    let chord: Vec<Event> = (0..16).map(|index| on(40 + index * 3, 0.0)).collect();
    let length = frames(0.25);
    let started = Instant::now();
    let audio = render(&mut synth, length, &chord);
    let elapsed = started.elapsed().as_secs_f64();
    let audio_seconds = length as f64 / f64::from(RATE);
    // Unoptimized test builds run many times slower than release builds.
    let budget = if cfg!(debug_assertions) { 15.0 } else { 1.0 };
    println!(
        "prism: 16 voices x 32 unison, {:.2}x realtime",
        elapsed / audio_seconds
    );
    assert!(
        elapsed < audio_seconds * budget,
        "{elapsed:.3} s for {audio_seconds} s"
    );
    assert!(peak(&audio) < 1.0);
}

/// A 16-bit mono WAV file.
fn write_wav(path: &std::path::Path, samples: &[f64]) {
    let data: Vec<u8> = samples
        .iter()
        .flat_map(|&sample| ((sample * 30_000.0) as i16).to_le_bytes())
        .collect();
    let mut file = Vec::new();
    file.extend_from_slice(b"RIFF");
    file.extend_from_slice(&(36 + data.len() as u32).to_le_bytes());
    file.extend_from_slice(b"WAVEfmt ");
    file.extend_from_slice(&16_u32.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&1_u16.to_le_bytes());
    file.extend_from_slice(&RATE.to_le_bytes());
    file.extend_from_slice(&(RATE * 2).to_le_bytes());
    file.extend_from_slice(&2_u16.to_le_bytes());
    file.extend_from_slice(&16_u16.to_le_bytes());
    file.extend_from_slice(b"data");
    file.extend_from_slice(&(data.len() as u32).to_le_bytes());
    file.extend_from_slice(&data);
    std::fs::write(path, file).expect("write wav");
}

#[test]
fn an_imported_wavetable_plays_and_is_saved() {
    let dir = std::env::temp_dir().join(format!("prism-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("Two Frames.wav");
    let samples: Vec<f64> = (0..FRAME_SIZE * 2)
        .map(|n| {
            let phase = (n % FRAME_SIZE) as f64 / FRAME_SIZE as f64;
            if n < FRAME_SIZE {
                (phase * std::f64::consts::TAU).sin()
            } else if phase < 0.5 {
                0.8
            } else {
                -0.8
            }
        })
        .collect();
    write_wav(&path, &samples);
    let blob = StateBlob(path.to_string_lossy().as_bytes().to_vec());
    assert_eq!(wavetable_name(&blob, 0), "Two Frames.wav");
    assert_eq!(wavetable_name(&blob, 1), "Two Frames.wav");
    let mut synth = prism_with(blob.clone()).expect("imported table");
    assert_eq!(synth.controller.save_blob(), Some(blob));
    sine(&mut synth);
    set(&mut synth, "A Table", USER_TABLE as f64);
    let first = render(&mut synth, frames(0.2), &[on(69, 0.0)]);
    assert_pitch(pitch(&first[0][frames(0.05)..frames(0.15)]), 440.0);
    synth.processor.reset();
    set(&mut synth, "A Position", 1.0);
    let second = render(&mut synth, frames(0.2), &[on(69, 0.0)]);
    assert_ne!(first[0], second[0]);

    // A single short cycle is stretched to one frame.
    let short = dir.join("Short.wav");
    let cycle: Vec<f64> = (0..600)
        .map(|n| (n as f64 / 600.0 * std::f64::consts::TAU).sin())
        .collect();
    write_wav(&short, &cycle);
    let blob = StateBlob(short.to_string_lossy().as_bytes().to_vec());
    let mut synth = prism_with(blob).expect("short cycle");
    set(&mut synth, "A Table", USER_TABLE as f64);
    assert!(peak(&render(&mut synth, frames(0.05), &[on(60, 0.0)])) > 0.01);

    let missing = StateBlob(
        dir.join("missing.wav")
            .to_string_lossy()
            .as_bytes()
            .to_vec(),
    );
    // A missing file keeps its reference and plays the first built-in table.
    let mut synth = prism_with(missing.clone()).expect("missing file falls back");
    assert_eq!(synth.controller.save_blob(), Some(missing));
    set(&mut synth, "A Table", USER_TABLE as f64);
    assert!(peak(&render(&mut synth, frames(0.05), &[on(60, 0.0)])) > 0.01);
    assert!(matches!(
        prism_with(StateBlob(vec![0xff])),
        Err(PluginError::InvalidState { .. })
    ));
    assert_eq!(
        wavetable_name(&StateBlob::default(), 0),
        "No wavetable imported"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn sixteen_factory_presets_load() {
    let registry = Registry::with_builtins();
    let presets: Vec<_> = factory_presets(&registry)
        .expect("factory presets build")
        .into_iter()
        .filter(|(entry, _)| entry.processor == PRISM_ID)
        .collect();
    assert!(presets.len() >= 16, "{} presets", presets.len());
    for (entry, preset) in presets {
        let mut synth = registry
            .instantiate(&preset.config, &SETUP)
            .expect(entry.name);
        let level = peak(&render(
            &mut synth,
            frames(0.3),
            &[on(48, 0.0), on(55, 0.0)],
        ));
        assert!((0.01..1.0).contains(&level), "{}: {level}", entry.name);
    }
}

/// Upward zero crossings of `samples`.
fn crossings(samples: &[f32]) -> usize {
    samples
        .windows(2)
        .filter(|pair| pair[0] < 0.0 && pair[1] >= 0.0)
        .count()
}

/// A clean sine on A4 with the pitch envelope set, rendered for `seconds`.
fn sweep(amount: f64, decay_ms: f64, curve: f64, seconds: f64) -> Vec<f32> {
    let mut synth = prism();
    sine(&mut synth);
    for (name, value) in [
        ("Amp Attack", 0.5),
        ("Pitch Env Amount", amount),
        ("Pitch Env Decay", decay_ms),
        ("Pitch Env Curve", curve),
    ] {
        set(&mut synth, name, value);
    }
    let [left, _] = render(&mut synth, frames(seconds), &[on(69, 0.0)]);
    left
}

#[test]
fn the_pitch_envelope_sweeps_down_to_the_note() {
    // A straight fall from +24 st over 100 ms starts at four times the note
    // and holds (4 - 1) / ln 4 times the note's cycles.
    let left = sweep(24.0, 100.0, 0.0, 0.3);
    assert_pitch(pitch(&left[..frames(0.003)]), 440.0 * 4.0);
    let expected = 440.0 * 0.1 * 3.0 / 4.0_f64.ln();
    let counted = crossings(&left[..frames(0.1)]) as f64;
    assert!(
        (counted - expected).abs() <= 2.0,
        "{counted} crossings in the sweep, expected {expected:.1}"
    );
    assert_pitch(pitch(&left[frames(0.12)..frames(0.3)]), 440.0);
}

#[test]
fn a_zap_pluck_sweeps_three_octaves_in_forty_milliseconds() {
    let left = sweep(36.0, 40.0, 0.5, 0.2);
    let start = pitch(&left[..frames(0.0015)]);
    assert!(start > 440.0 * 6.0, "starts high: {start:.0} Hz");
    assert_pitch(pitch(&left[frames(0.05)..frames(0.2)]), 440.0);
}

#[test]
fn wide_detune_curves_reach_two_hundred_cents() {
    let outer = |curve: f64| {
        let mut synth = prism();
        sine(&mut synth);
        for (name, value) in [
            ("A Unison", 7.0),
            ("A Detune", 1.0),
            ("A Blend", 1.0),
            ("A Spread", 0.0),
            ("A Detune Curve", curve),
        ] {
            set(&mut synth, name, value);
        }
        let [left, _] = render(&mut synth, frames(1.0), &[on(69, 0.0)]);
        let power = |cents: f64| {
            crate::builtin::test_support::tone_power(
                &left[frames(0.1)..],
                440.0 * (cents / 1_200.0).exp2(),
            )
        };
        (power(100.0), power(200.0))
    };
    let (linear_100, linear_200) = outer(0.0);
    assert!(linear_100 > linear_200 * 10.0, "linear stops at 100 cents");
    for curve in [1.0, 2.0] {
        let (_, wide_200) = outer(curve);
        assert!(
            wide_200 > linear_200 * 10.0,
            "curve {curve} reaches 200 cents: {wide_200} against {linear_200}"
        );
    }
}

#[test]
fn the_detune_range_widens_linear_unison_to_two_hundred_cents() {
    let outer = |range: Option<f64>| {
        let mut synth = prism();
        sine(&mut synth);
        for (name, value) in [
            ("A Unison", 7.0),
            ("A Detune", 1.0),
            ("A Blend", 1.0),
            ("A Spread", 0.0),
        ] {
            set(&mut synth, name, value);
        }
        if let Some(range) = range {
            set(&mut synth, "A Detune Range (cents)", range);
        }
        let [left, _] = render(&mut synth, frames(1.0), &[on(69, 0.0)]);
        left
    };
    let power = |left: &[f32], cents: f64| {
        crate::builtin::test_support::tone_power(
            &left[frames(0.1)..],
            440.0 * (cents / 1_200.0).exp2(),
        )
    };
    // The default range is the old fixed 100 cents, sample for sample.
    assert_eq!(outer(None), outer(Some(100.0)));
    let wide = outer(Some(200.0));
    let narrow = outer(None);
    assert!(
        power(&wide, 200.0) > power(&narrow, 200.0) * 10.0,
        "a 200 cent range reaches 200 cents"
    );
}

#[test]
fn new_lfo_shapes_stay_in_range_and_gates_read_open_or_closed() {
    use super::config::{GATE_PATTERNS, LFO_GATE, LFO_SHAPE_LABELS};
    use super::patch::lfo_value;
    for shape in 0..LFO_SHAPE_LABELS.len() {
        for step in 0..1_000 {
            let value = lfo_value(shape, step as f64 * 0.0137);
            assert!((-1.0..=1.0).contains(&value), "{shape}: {value}");
        }
    }
    for (index, pattern) in GATE_PATTERNS.iter().enumerate() {
        for step in 0..16 {
            let middle = (step as f64 + 0.5) / 16.0;
            let open = pattern >> step & 1 == 1;
            let expected = if open { 0.0 } else { -1.0 };
            assert_eq!(lfo_value(LFO_GATE + index, middle), expected);
        }
    }
}

#[test]
fn a_gate_lfo_on_amp_chops_the_sound() {
    let rms = |samples: &[f32]| {
        (samples.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / samples.len() as f64).sqrt()
    };
    let play = |gated: bool| {
        let mut synth = prism();
        sine(&mut synth);
        for (name, value) in [
            ("Amp Sustain", 1.0),
            ("LFO 1 Shape", 9.0),
            ("LFO 1 Rate", 4.0),
            ("LFO 1 Retrigger", 1.0),
            ("Mod 2 Source", 4.0),
            ("Mod 2 Destination", 15.0),
            ("Mod 2 Amount", if gated { 1.0 } else { 0.0 }),
        ] {
            set(&mut synth, name, value);
        }
        let [left, _] = render(&mut synth, frames(0.5), &[on(69, 0.0)]);
        left
    };
    let (gated, open) = (play(true), play(false));
    // Gate 50% at 4 Hz: open for the first 125 ms of each 250 ms cycle.
    let window = |from: f64, to: f64| frames(from)..frames(to);
    let closed_level = rms(&gated[window(0.15, 0.235)]);
    let reference = rms(&open[window(0.27, 0.36)]);
    let open_level = rms(&gated[window(0.27, 0.36)]);
    assert!(
        closed_level < reference * 0.01,
        "{closed_level} vs {reference}"
    );
    assert!(
        (open_level / reference - 1.0).abs() < 0.05,
        "{open_level} vs {reference}"
    );
}

#[test]
fn each_oscillator_imports_its_own_wavetable() {
    let dir = std::env::temp_dir().join(format!("prism-osc-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let square = dir.join("Square.wav");
    let samples: Vec<f64> = (0..FRAME_SIZE)
        .map(|n| if n < FRAME_SIZE / 2 { 0.8 } else { -0.8 })
        .collect();
    write_wav(&square, &samples);
    assert!(check_wavetable(&square).is_ok());
    assert!(check_wavetable(&dir.join("missing.wav")).is_err());
    let file = square.to_string_lossy().into_owned();

    let mut config = ProcessorConfig::new(ProcessorId::new(PRISM_ID));
    set_wavetable(PRISM_ID, &mut config.state, Some(1), Some(file.clone())).expect("set B");
    let tables = PrismWavetables::from_blob(&config.state.blob).expect("blob");
    assert_eq!(
        (tables.file(0), tables.file(1)),
        (None, Some(file.as_str()))
    );
    assert_eq!(
        wavetable_name(&config.state.blob, 0),
        "No wavetable imported"
    );
    assert_eq!(wavetable_name(&config.state.blob, 1), "Square.wav");
    // Loading selects the imported table of that oscillator only.
    let table = |state: &crate::ProcessorState, id: u32| {
        state
            .params
            .iter()
            .find(|param| param.id == ParamId(id))
            .map(|param| param.value)
    };
    assert_eq!(table(&config.state, 17), Some(USER_TABLE as f64));
    assert_eq!(table(&config.state, 1), None);

    // A on its imported slot without a file plays the first built-in; B
    // plays the square. Both on the imported slot sound different.
    let render_osc = |blob: StateBlob, osc: &str| {
        let mut synth = prism_with(blob).expect("prism");
        sine(&mut synth);
        for (name, value) in [
            ("A On", if osc == "A" { 1.0 } else { 0.0 }),
            ("B On", if osc == "B" { 1.0 } else { 0.0 }),
            ("A Table", USER_TABLE as f64),
            ("B Table", USER_TABLE as f64),
            ("B Position", 0.0),
        ] {
            set(&mut synth, name, value);
        }
        render(&mut synth, frames(0.1), &[on(57, 0.0)])
    };
    let a = render_osc(config.state.blob.clone(), "A");
    let b = render_osc(config.state.blob.clone(), "B");
    assert!(peak(&a) > 0.01 && peak(&b) > 0.01);
    assert_ne!(a[0], b[0]);

    // Matching files go back to the original single-path blob.
    set_wavetable(PRISM_ID, &mut config.state, Some(0), Some(file.clone())).expect("set A");
    assert_eq!(config.state.blob, StateBlob(file.clone().into_bytes()));
    set_wavetable(PRISM_ID, &mut config.state, None, None).expect("clear");
    assert!(config.state.blob.0.is_empty());
    assert!(set_wavetable(PRISM_ID, &mut config.state, Some(2), None).is_err());
    std::fs::remove_dir_all(&dir).ok();
}
