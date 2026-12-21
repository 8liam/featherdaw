//! Stack tests. The checking allocator is installed for the test binary in
//! `synth/tests.rs`, so `assert_no_alloc` fails on any audio-thread allocation.

use std::time::Instant;

use assert_no_alloc::assert_no_alloc;

use super::arp::{Arp, Mode, Poll, Settings};
use super::config::{MOD_DESTINATIONS, WAVES};
use super::factory;
use super::fx::Rack;
use crate::registry::ProcessorFactory;
use crate::state::ProcessorState;
use crate::{
    Event, EventKind, NoteEvent, ProcessBlock, ProcessSetup, ProcessorInstance, TransportInfo,
};

const RATE: u32 = 48_000;
const BLOCK: usize = 256;
const SETUP: ProcessSetup = ProcessSetup {
    sample_rate: RATE,
    max_block_frames: BLOCK,
};

fn stack() -> ProcessorInstance {
    let mut instance = factory()
        .create(&ProcessorState::default())
        .expect("stack builds");
    instance.processor.prepare(&SETUP);
    instance
}

fn set(instance: &mut ProcessorInstance, name: &str, value: f64) {
    let id = instance
        .controller
        .params()
        .iter()
        .find(|param| param.name == name)
        .expect(name)
        .id;
    let processor = &mut instance.processor;
    assert_no_alloc(|| processor.set_param(id, value));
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

fn on(key: u8, offset: usize) -> Event {
    Event {
        offset: offset as u32,
        kind: EventKind::NoteOn(note(key)),
    }
}

fn off(key: u8, offset: usize) -> Event {
    Event {
        offset: offset as u32,
        kind: EventKind::NoteOff(note(key)),
    }
}

fn frames(seconds: f64) -> usize {
    (seconds * f64::from(RATE)) as usize
}

/// Renders in blocks. With a tempo, the transport plays from beat 0.
fn render(
    instance: &mut ProcessorInstance,
    length: usize,
    events: &[Event],
    tempo: Option<f64>,
) -> [Vec<f32>; 2] {
    let mut out = [vec![f32::NAN; length], vec![f32::NAN; length]];
    let [left, right] = &mut out;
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
        let transport = tempo.map_or_else(TransportInfo::default, |tempo| TransportInfo {
            playing: true,
            tempo,
            position_beats: start as f64 * tempo / 60.0 / f64::from(RATE),
            beats_per_bar: 4,
        });
        let processor = &mut instance.processor;
        let (l, r) = (&mut left[start..end], &mut right[start..end]);
        let events = &local;
        assert_no_alloc(|| {
            let mut block = ProcessBlock {
                frames: end - start,
                inputs: [&silence[..end - start]; 2],
                outputs: [l, r],
                events,
                transport,
                sidechain: None,
            };
            processor.process(&mut block);
        });
    }
    out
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
    (peak, (squares / (2 * audio[0].len()).max(1) as f64).sqrt())
}

fn pitch(samples: &[f32]) -> f64 {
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

fn assert_pitch(observed: f64, expected: f64) {
    assert!(
        (observed / expected - 1.0).abs() < 0.03,
        "expected {expected:.2} Hz, got {observed:.2} Hz"
    );
}

/// One sine oscillator, no filter, a flat envelope and no effects.
fn sine_patch(instance: &mut ProcessorInstance) {
    for (name, value) in [
        ("Osc 1 Wave", 0.0),
        ("Osc 2 On", 0.0),
        ("Filter 1 Type", 0.0),
        ("Env 1 Attack", 0.5),
        ("Env 1 Sustain", 1.0),
        ("Env 1 Release", 1.0),
    ] {
        set(instance, name, value);
    }
}

#[test]
fn default_patch_renders_finite_audio_without_allocating() {
    let mut synth = stack();
    let audio = render(
        &mut synth,
        frames(0.5),
        &[on(60, 17), off(60, frames(0.3))],
        None,
    );
    assert!(
        audio
            .iter()
            .all(|channel| channel[..17].iter().all(|&s| s == 0.0))
    );
    let (peak, rms) = level(&audio);
    assert!(
        (0.02..1.0).contains(&peak) && rms > 0.002,
        "peak {peak}, RMS {rms}"
    );
    assert_ne!(audio[0], audio[1], "hyper saw spread is stereo");
    // The default release is 300 ms, so the tail has ended a second later.
    let tail = render(&mut synth, frames(1.0), &[], None);
    assert!(tail[0][frames(0.8)..].iter().all(|&s| s == 0.0));
    render(&mut synth, BLOCK, &[on(64, 0)], None);
    let processor = &mut synth.processor;
    assert_no_alloc(|| processor.reset());
    assert_eq!(level(&render(&mut synth, BLOCK, &[], None)), (0.0, 0.0));
}

#[test]
fn a_sine_patch_plays_in_tune_and_bends() {
    let mut synth = stack();
    sine_patch(&mut synth);
    let audio = render(&mut synth, frames(0.2), &[on(69, 0)], None);
    assert_pitch(pitch(&audio[0][frames(0.05)..frames(0.18)]), 440.0);
    synth.processor.reset();
    let bend = Event {
        offset: 0,
        kind: EventKind::PitchBend {
            channel: 0,
            value: 1.0,
        },
    };
    let audio = render(&mut synth, frames(0.2), &[bend, on(69, 0)], None);
    assert_pitch(
        pitch(&audio[0][frames(0.05)..frames(0.18)]),
        440.0 * 2.0_f64.powf(2.0 / 12.0),
    );
}

#[test]
fn legato_glide_moves_between_keys() {
    let mut synth = stack();
    sine_patch(&mut synth);
    set(&mut synth, "Voice Mode", 2.0);
    set(&mut synth, "Glide", 60.0);
    let audio = render(
        &mut synth,
        frames(0.65),
        &[on(69, 0), on(81, frames(0.15)), off(81, frames(0.36))],
        None,
    );
    let left = &audio[0];
    assert_pitch(pitch(&left[frames(0.05)..frames(0.14)]), 440.0);
    assert_pitch(pitch(&left[frames(0.25)..frames(0.34)]), 880.0);
    assert_pitch(pitch(&left[frames(0.48)..frames(0.62)]), 440.0);
}

#[test]
fn every_wave_filter_pair_mode_and_destination_stays_finite() {
    for wave in 0..WAVES.len() {
        for filter in 0..6 {
            let mut synth = stack();
            for (name, value) in [
                ("Osc 1 Wave", wave as f64),
                ("Osc 2 Wave", wave as f64),
                ("Osc 3 On", 1.0),
                ("Osc 4 On", 1.0),
                ("Osc 1>2 Mode", (filter % 4) as f64),
                ("Osc 3>4 Mode", ((filter + 1) % 4) as f64),
                ("Osc 1>2 Amount", 1.0),
                ("Filter 1 Type", filter as f64),
                ("Filter 1 Resonance", 1.0),
                ("Filter 1 Drive", 1.0),
                ("Filter 2 Type", ((filter + 2) % 6) as f64),
                ("Filter Routing", (filter % 2) as f64),
                ("LFO 1 Wave", filter as f64),
                ("LFO 2 Sync", (wave + filter) as f64 % 12.0),
                ("Unison Voices", 2.0),
            ] {
                set(&mut synth, name, value);
            }
            for slot in 0..8 {
                let destination = 1 + (slot * 3 + wave + filter) % (MOD_DESTINATIONS.len() - 1);
                let base = format!("Mod {}", slot + 1);
                set(
                    &mut synth,
                    &format!("{base} Source"),
                    (1 + (slot + filter) % 9) as f64,
                );
                set(
                    &mut synth,
                    &format!("{base} Destination"),
                    destination as f64,
                );
                set(
                    &mut synth,
                    &format!("{base} Amount"),
                    if slot % 2 == 0 { 1.0 } else { -1.0 },
                );
            }
            let audio = render(
                &mut synth,
                frames(0.15),
                &[on(36, 0), on(96, 5)],
                Some(140.0),
            );
            let (peak, _) = level(&audio);
            assert!(peak < 1.0, "wave {wave} filter {filter}: peak {peak}");
        }
    }
}

#[test]
fn every_parameter_sets_at_its_limits_without_allocating() {
    let mut synth = stack();
    let params = synth.controller.params().to_vec();
    for param in &params {
        for value in [param.min, param.max, param.default, f64::NAN, 1.0e9] {
            let processor = &mut synth.processor;
            assert_no_alloc(|| processor.set_param(param.id, value));
        }
    }
    let audio = render(&mut synth, frames(0.1), &[on(60, 0)], None);
    level(&audio);
}

fn settings(mode: Mode, octaves: usize, swing: f64) -> Settings {
    Settings {
        mode,
        step: 0.25,
        octaves,
        gate: 0.5,
        swing,
    }
}

/// Plays `steps` arpeggio steps and returns the frames where each one fired.
fn fire_times(tempo: f64, settings: &Settings, steps: usize) -> Vec<usize> {
    let per_frame = tempo / 60.0 / f64::from(RATE);
    let mut arp = Arp::default();
    for key in [60, 64, 67] {
        arp.press(note(key), false);
    }
    assert_eq!(arp.held(), 3);
    let mut now = 0;
    let mut fired = Vec::new();
    while fired.len() < steps {
        match arp.poll(settings, per_frame) {
            Poll::Fire => {
                fired.push(now);
                arp.fire(settings);
            }
            Poll::Release => {
                arp.release();
            }
            Poll::Wait(wait) => {
                now += wait;
                arp.advance(per_frame * wait as f64);
            }
            Poll::Idle => unreachable!("notes are held"),
        }
    }
    fired
}

#[test]
fn arp_steps_follow_the_tempo_and_swing() {
    let straight = settings(Mode::Up, 1, 0.0);
    // A sixteenth is 6000 frames at 120 BPM and 4800 at 150.
    assert_eq!(fire_times(120.0, &straight, 4), [0, 6_000, 12_000, 18_000]);
    assert_eq!(fire_times(150.0, &straight, 4), [0, 4_800, 9_600, 14_400]);
    // Full swing delays every second step by half a step.
    let swung = settings(Mode::Up, 1, 1.0);
    assert_eq!(fire_times(120.0, &swung, 4), [0, 9_000, 12_000, 21_000]);
}

fn sequence(mode: Mode, octaves: usize, steps: usize) -> Vec<Vec<u8>> {
    let settings = settings(mode, octaves, 0.0);
    let mut arp = Arp::default();
    for key in [64, 60, 67] {
        arp.press(note(key), false);
    }
    (0..steps)
        .map(|_| {
            let (_, started) = arp.fire(&settings);
            arp.advance(settings.step);
            started.notes[..started.len].iter().map(|n| n.key).collect()
        })
        .collect()
}

#[test]
fn arp_modes_order_the_held_keys() {
    let keys = |steps: Vec<Vec<u8>>| steps.into_iter().flatten().collect::<Vec<_>>();
    assert_eq!(keys(sequence(Mode::Up, 2, 7)), [60, 64, 67, 72, 76, 79, 60]);
    assert_eq!(keys(sequence(Mode::Down, 1, 4)), [67, 64, 60, 67]);
    assert_eq!(keys(sequence(Mode::UpDown, 1, 6)), [60, 64, 67, 64, 60, 64]);
    assert_eq!(
        sequence(Mode::Chord, 2, 3),
        [vec![60, 64, 67], vec![72, 76, 79], vec![60, 64, 67]]
    );
    let random = keys(sequence(Mode::Random, 1, 32));
    assert!(random.iter().all(|key| [60, 64, 67].contains(key)));
    assert!([60, 64, 67].iter().all(|key| random.contains(key)));
}

/// Frames where the sound starts after at least 200 frames of silence.
fn onsets(samples: &[f32]) -> Vec<usize> {
    let mut quiet = 0;
    let mut found = Vec::new();
    for (index, sample) in samples.iter().enumerate() {
        if sample.abs() > 1.0e-3 {
            if quiet >= 200 {
                found.push(index);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    found
}

#[test]
fn arp_audio_follows_the_song_tempo() {
    for (tempo, step) in [(120.0, 6_000), (150.0, 4_800)] {
        let mut synth = stack();
        for (name, value) in [
            ("Arp On", 1.0),
            ("Arp Gate", 0.5),
            ("Env 1 Attack", 0.5),
            ("Env 1 Sustain", 1.0),
            ("Env 1 Release", 1.0),
        ] {
            set(&mut synth, name, value);
        }
        let chord = [on(60, 0), on(64, 0), on(67, 0)];
        let audio = render(&mut synth, step * 8 + 100, &chord, Some(tempo));
        // The first step starts at frame 0 with no silence before it, so
        // only the steps after it are timed, onset to onset. The DC
        // blocker's fading tail from the step before moves each threshold
        // crossing by up to 3 frames (0.06 ms), hence 4 frames of slack.
        let starts = onsets(&audio[0]);
        assert!(starts.len() >= 7, "{tempo} BPM: onsets {starts:?}");
        for pair in starts.windows(2) {
            let gap = pair[1] - pair[0];
            assert!(gap.abs_diff(step) <= 4, "{tempo} BPM: onsets {starts:?}");
        }
    }
}

#[test]
fn the_arp_plays_steps_where_a_held_chord_sustains() {
    let mut held = stack();
    let mut arp = stack();
    set(&mut arp, "Arp On", 1.0);
    let chord = [on(60, 0), on(64, 0), on(67, 0)];
    let plain = render(&mut held, frames(0.5), &chord, None);
    let stepped = render(&mut arp, frames(0.5), &chord, None);
    assert_ne!(plain[0], stepped[0]);
    assert!(level(&stepped).0 > 0.02);
    // Lifting every key stops the arpeggio.
    let lifted = render(
        &mut arp,
        frames(1.0),
        &[off(60, 0), off(64, 0), off(67, 0)],
        None,
    );
    assert!(lifted[0][frames(0.7)..].iter().all(|&s| s == 0.0));
}

#[test]
fn effects_reach_their_units_and_the_reverb_rings_on() {
    assert!(Rack::new().fully_routed());
    let tail = |reverb: f64| {
        let mut synth = stack();
        set(&mut synth, "Env 1 Release", 1.0);
        set(&mut synth, "Reverb On", reverb);
        let audio = render(
            &mut synth,
            frames(0.6),
            &[on(60, 0), off(60, frames(0.1))],
            None,
        );
        level(&[
            audio[0][frames(0.3)..].to_vec(),
            audio[1][frames(0.3)..].to_vec(),
        ])
        .1
    };
    assert_eq!(tail(0.0), 0.0);
    assert!(tail(1.0) > 1.0e-4);
    let mut synth = stack();
    for name in ["Chorus On", "Phaser On", "Delay On", "EQ On", "Reverb On"] {
        set(&mut synth, name, 1.0);
    }
    set(&mut synth, "EQ Low", 12.0);
    let audio = render(&mut synth, frames(0.3), &[on(48, 0)], Some(128.0));
    let (peak, rms) = level(&audio);
    assert!(peak < 1.0 && rms > 0.002, "peak {peak}, RMS {rms}");
}

/// Heaviest patch: four hyper saws of nine voices, sixteen voices sounding.
#[test]
#[ignore = "wall-clock CPU budget, unreliable on a loaded machine: run with `cargo test -p studio-plugin --release -- --ignored`"]
fn a_full_patch_renders_inside_the_cpu_budget() {
    let mut synth = stack();
    for osc in 1..=4 {
        set(&mut synth, &format!("Osc {osc} On"), 1.0);
        set(&mut synth, &format!("Osc {osc} Wave"), 5.0);
        set(&mut synth, &format!("Osc {osc} Hyper Voices"), 9.0);
    }
    for (name, value) in [
        ("Unison Voices", 2.0),
        ("Filter 2 Type", 3.0),
        ("Mod 1 Source", 5.0),
        ("Mod 1 Destination", 13.0),
        ("Mod 1 Amount", 0.3),
        ("Reverb On", 1.0),
        ("Delay On", 1.0),
    ] {
        set(&mut synth, name, value);
    }
    let chord: Vec<Event> = [48, 55, 60, 64, 67, 71, 72, 76]
        .into_iter()
        .map(|key| on(key, 0))
        .collect();
    let length = frames(1.0);
    let started = Instant::now();
    let audio = render(&mut synth, length, &chord, None);
    let elapsed = started.elapsed().as_secs_f64();
    level(&audio);
    // Unoptimized test builds are far slower than release; the budget keeps
    // headroom for a loaded machine running the whole workspace in parallel.
    let budget = if cfg!(debug_assertions) { 12.0 } else { 0.5 };
    println!("full Stack patch: {elapsed:.3} s per second of audio (budget {budget} s)");
    assert!(elapsed < budget, "{elapsed:.3} s for 1 s of audio");
}

#[test]
fn every_factory_preset_loads_and_plays_without_allocating() {
    let registry = crate::Registry::with_builtins();
    let presets = crate::factory_presets(&registry).expect("presets build");
    let mut count = 0;
    for (entry, preset) in presets
        .iter()
        .filter(|(entry, _)| entry.processor == super::STACK_ID)
    {
        let mut instance = registry
            .instantiate(&preset.config, &SETUP)
            .expect("preset instantiates");
        let audio = render(
            &mut instance,
            frames(0.4),
            &[on(48, 0), on(55, 0)],
            Some(128.0),
        );
        let (peak, _) = level(&audio);
        assert!((0.01..1.0).contains(&peak), "{}: peak {peak}", entry.name);
        count += 1;
    }
    assert!(count >= 16, "only {count} Stack presets");
}

/// Pearson correlation of the two channels: 1 is mono, lower is wider.
fn correlation([left, right]: &[Vec<f32>; 2]) -> f64 {
    let (mut lr, mut ll, mut rr) = (0.0, 0.0, 0.0);
    for (l, r) in left.iter().zip(right) {
        let (l, r) = (f64::from(*l), f64::from(*r));
        lr += l * r;
        ll += l * l;
        rr += r * r;
    }
    lr / (ll * rr).sqrt().max(f64::MIN_POSITIVE)
}

/// A plain saw (no hyper saw) through an open filter, held for `seconds`,
/// with the settle-in skipped.
fn saw_unison(settings: &[(&str, f64)], seconds: f64) -> [Vec<f32>; 2] {
    let mut synth = stack();
    sine_patch(&mut synth);
    set(&mut synth, "Osc 1 Wave", 2.0);
    set(&mut synth, "Unison Width", 1.0);
    set(&mut synth, "Unison Detune (cents)", 20.0);
    for (name, value) in settings {
        set(&mut synth, name, *value);
    }
    let length = frames(seconds);
    let audio = render(&mut synth, length, &[on(57, 0)], None);
    let skip = frames(0.1);
    audio.map(|channel| channel[skip..].to_vec())
}

#[test]
fn eight_unison_voices_widen_the_stereo_image() {
    let one = correlation(&saw_unison(&[("Unison Voices", 1.0)], 1.0));
    let eight = correlation(&saw_unison(&[("Unison Voices", 8.0)], 1.0));
    let narrow = correlation(&saw_unison(
        &[("Unison Voices", 8.0), ("Unison Width", 0.2)],
        1.0,
    ));
    assert!(one > 0.999, "one voice is mono: {one}");
    assert!(eight < 0.6, "eight detuned voices spread: {eight}");
    assert!(
        narrow > eight,
        "less width, less spread: {narrow} against {eight}"
    );
}

#[test]
fn unison_mix_trades_the_centre_copy_against_the_sides() {
    let centre = correlation(&saw_unison(
        &[("Unison Voices", 5.0), ("Unison Mix", 0.0)],
        1.0,
    ));
    let even = correlation(&saw_unison(&[("Unison Voices", 5.0)], 1.0));
    let sides = correlation(&saw_unison(
        &[("Unison Voices", 5.0), ("Unison Mix", 1.0)],
        1.0,
    ));
    assert!(centre > 0.999, "only the centre copy plays: {centre}");
    assert!(sides < even, "sides only are wider: {sides} against {even}");
}

#[test]
fn drift_wanders_the_pitch_by_a_few_cents() {
    let length = 2.0;
    let steady = saw_unison(&[], length);
    let drifting = saw_unison(&[("Unison Drift", 1.0)], length);
    assert_ne!(steady, drifting);
    let expected = 220.0;
    let window = frames(0.25);
    let mut spread = (f64::MAX, f64::MIN);
    for chunk in drifting[0].chunks_exact(window) {
        let hz = pitch(chunk);
        let cents = 1_200.0 * (hz / expected).log2();
        assert!(cents.abs() < 8.0, "drift stays within a few cents: {cents}");
        spread = (spread.0.min(cents), spread.1.max(cents));
    }
    assert!(spread.1 - spread.0 > 0.5, "the pitch moves: {spread:?}");
}

#[test]
fn random_phase_scatters_the_unison_copies_at_the_attack() {
    let start = |random: f64| {
        let mut synth = stack();
        sine_patch(&mut synth);
        set(&mut synth, "Osc 1 Wave", 2.0);
        set(&mut synth, "Unison Voices", 8.0);
        set(&mut synth, "Unison Detune (cents)", 0.0);
        set(&mut synth, "Unison Width", 0.0);
        set(&mut synth, "Random Phase", random);
        set(&mut synth, "Level", 0.05);
        let audio = render(&mut synth, frames(0.05), &[on(57, 0)], None);
        level(&audio).0
    };
    // Copies in phase add up to eight times one saw; scattered ones do not.
    let aligned = start(0.0);
    let scattered = start(1.0);
    assert!(scattered < aligned * 0.7, "{scattered} against {aligned}");
}

#[test]
fn the_wide_hyper_curve_spreads_the_saws_further() {
    let width = |curve: f64| {
        let mut synth = stack();
        sine_patch(&mut synth);
        set(&mut synth, "Osc 1 Wave", 5.0);
        set(&mut synth, "Osc 1 Hyper Detune", 1.0);
        set(&mut synth, "Osc 1 Hyper Spread", 0.0);
        set(&mut synth, "Hyper Curve", curve);
        let audio = render(&mut synth, frames(1.0), &[on(57, 0)], None);
        // The outermost saw sits 1 semitone up on the classic curve and 2 on
        // the wide one.
        let outer = 220.0 * 2.0_f64.powf(2.0 / 12.0);
        crate::builtin::test_support::tone_power(&audio[0][frames(0.1)..], outer)
    };
    let classic = width(0.0);
    let wide = width(1.0);
    assert!(wide > classic * 10.0, "{wide} against {classic}");
}

#[test]
fn stopping_the_transport_ends_an_arp_whose_note_off_was_lost() {
    let mut arp = stack();
    set(&mut arp, "Arp On", 1.0);
    let chord = [on(60, 0), on(64, 0), on(67, 0)];
    let playing = render(&mut arp, frames(0.5), &chord, Some(120.0));
    assert!(level(&playing).0 > 0.02);
    // Stopped, and the chord's note offs never arrive.
    let stopped = render(&mut arp, frames(10.0), &[], None);
    assert!(stopped[0][frames(1.0)..].iter().all(|&s| s == 0.0));
}
