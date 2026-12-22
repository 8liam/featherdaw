use std::time::Instant;

use super::config::*;
use super::layout::lanes;
use super::patterns::{FACTORY, StutterPattern, StutterPatterns, curve_problem};
use super::stutter::factory;
use crate::builtin::test_support::*;
use crate::param::ParamId;
use crate::processor::{EventKind, NoteEvent, TransportInfo};
use crate::registry::{ProcessorFactory, Readout};
use crate::state::{ProcessorState, StateBlob};

/// One 4/4 bar at the fallback 120 BPM.
const BAR: usize = 96_000;
/// Each sample names its frame, small enough to stay well inside 0 to 1.
const RAMP_SCALE: f32 = 1.0e6;

/// The slot of the factory pattern called `name`.
fn slot(name: &str) -> f64 {
    FACTORY
        .iter()
        .position(|(label, _)| *label == name)
        .expect("factory pattern exists") as f64
}

/// A rig playing `pattern` with no smoothing, so reads are exact.
fn hard_rig(pattern: f64) -> Rig {
    let mut rig = Rig::new(&factory());
    rig.set(PATTERN, pattern);
    rig.set(SMOOTH, 0.0);
    rig
}

fn ramp(frames: usize) -> Vec<f32> {
    (0..frames).map(|n| n as f32 / RAMP_SCALE).collect()
}

/// Largest step between neighbouring samples.
fn max_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0, |most, pair| most.max((pair[1] - pair[0]).abs()))
}

/// The first slot holding a unity pattern.
fn unity_slot() -> f64 {
    StutterPatterns::factory()
        .patterns()
        .iter()
        .position(|pattern| *pattern == StutterPattern::unity())
        .expect("the bank has unity slots") as f64
}

#[test]
fn a_unity_pattern_passes_audio_unchanged() {
    let mut rig = Rig::new(&factory());
    rig.set(PATTERN, unity_slot());
    let input = noise(0.5, BAR * 2, 7);
    let other = sine(330.0, 0.4, BAR * 2);
    let [left, right] = rig.run(&input, &other);
    for (out, dry) in left.iter().zip(&input).chain(right.iter().zip(&other)) {
        assert!((out - dry).abs() <= 1.0e-6, "{out} against {dry}");
    }
}

#[test]
fn half_time_plays_the_bar_at_half_speed() {
    let mut rig = hard_rig(slot("Half-time"));
    let output = rig.mono(&ramp(BAR * 2));
    // In the second bar the read head starts at the bar start and moves half
    // a frame per frame, so the ramp's slope halves.
    let (from, to) = (BAR + BAR / 10, BAR + BAR * 9 / 10);
    let slope = (output[to] - output[from]) / (to - from) as f32 * RAMP_SCALE;
    assert!((slope - 0.5).abs() < 0.01, "slope {slope}");
    let start = output[from] * RAMP_SCALE;
    let expected = BAR as f32 + (BAR / 10) as f32 / 2.0;
    assert!((start - expected).abs() < 2.0, "{start} against {expected}");
}

#[test]
fn reverse_tail_plays_backwards_in_the_second_half() {
    let mut rig = hard_rig(slot("Reverse tail"));
    let output = rig.mono(&ramp(BAR * 2));
    let (from, to) = (BAR + BAR * 6 / 10, BAR + BAR * 9 / 10);
    let slope = (output[to] - output[from]) / (to - from) as f32 * RAMP_SCALE;
    // Volume falls too, so only the direction and rough speed are checked.
    assert!(slope < -0.5, "slope {slope}");
}

#[test]
fn the_gate_silences_its_off_steps() {
    let mut rig = Rig::new(&factory());
    rig.set(PATTERN, slot("Gate 1-16"));
    let output = rig.mono(&vec![1.0; BAR]);
    let step = BAR / 16;
    let edge = step / 10;
    for index in 0..16 {
        let middle = &output[index * step + edge..(index + 1) * step - edge];
        if index % 2 == 0 {
            assert!(middle.iter().all(|sample| *sample > 0.99), "step {index}");
        } else {
            assert!(peak(middle) < 1.0e-3, "step {index}: {}", peak(middle));
        }
    }
}

#[test]
fn smoothing_takes_the_click_out_of_jumps() {
    // A sine's own largest step at this frequency and level.
    // A quarter cycle off every beat, so a jump back lands on a peak.
    let (freq, level) = (232.5, 0.5);
    let natural = 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32 * level;
    for name in [
        "Quarter repeat",
        "Triplet stutter",
        "Build roll",
        "Gate 1-16",
    ] {
        let input = sine(freq, level, BAR * 2);
        let mut smooth = Rig::new(&factory());
        smooth.set(PATTERN, slot(name));
        let output = smooth.mono(&input);
        assert_finite(&output);
        let step = max_step(&output);
        assert!(step < natural * 2.5, "{name}: step {step}, sine {natural}");

        let mut hard = hard_rig(slot(name));
        let raw = max_step(&hard.mono(&input));
        assert!(raw > natural * 5.0, "{name}: no jump to smooth, raw {raw}");
    }
}

#[test]
fn tempo_and_meter_changes_mid_stream_stay_safe() {
    let mut rig = Rig::new(&factory());
    rig.set(PATTERN, slot("Tape stop"));
    let input = sine(440.0, 0.5, BLOCK);
    let tempos = [120.0, 30.0, 522.0, 1.0e9, f64::NAN, 0.0, -5.0, 10.0, 200.0];
    let mut position = 0.0;
    for block in 0..2_000 {
        let tempo = tempos[block % tempos.len()];
        rig.transport = TransportInfo {
            playing: true,
            tempo,
            position_beats: if block % 7 == 3 { f64::NAN } else { position },
            beats_per_bar: (block % 9) as u8,
        };
        position += 0.05;
        let output = rig.mono(&input);
        assert_finite(&output);
        assert!(peak(&output) <= 0.5 + 1.0e-4, "block {block}");
    }
}

#[test]
fn bad_input_and_values_do_not_poison_the_buffer() {
    let mut rig = Rig::new(&factory());
    rig.set(PATTERN, slot("Quarter repeat"));
    for id in [
        MIX, PATTERN, LENGTH, TRIGGER, SMOOTH, BASE_NOTE, HOLD, LATCH, VELOCITY,
    ] {
        rig.change(id, f64::NAN);
        rig.change(id, f64::INFINITY);
        rig.change(id, -1.0e9);
    }
    let mut input = sine(220.0, 0.5, BAR);
    input[100] = f32::NAN;
    input[200] = f32::INFINITY;
    let output = rig.mono(&input);
    assert_finite(&output);
}

#[test]
fn bar_trigger_follows_the_song_and_free_starts_at_play() {
    for (trigger, expected) in [(TRIGGER_BAR, 0.5), (TRIGGER_FREE, 0.0)] {
        let factory = factory();
        let mut state = ProcessorState::default();
        state.set_param(ParamId(TRIGGER), Some(trigger as f64));
        let instance = factory.create(&state).expect("creates");
        let mut rig = Rig::from_processor(instance.processor, SAMPLE_RATE);
        rig.transport = TransportInfo {
            playing: true,
            tempo: 120.0,
            position_beats: 2.0,
            beats_per_bar: 4,
        };
        rig.mono(&vec![0.0; BLOCK]);
        let cycle = match instance.controller.readout() {
            Some(Readout::Gain(gain)) => gain.cycle,
            _ => None,
        }
        .expect("a gain readout with a playhead");
        let block = BLOCK as f32 / 24_000.0 / 4.0;
        assert!(
            (cycle - expected - block).abs() < 1.0e-4,
            "{trigger}: {cycle}"
        );
    }
}

#[test]
fn the_pattern_parameter_switches_patterns_live() {
    let mut rig = hard_rig(unity_slot());
    let input = ramp(BAR * 2);
    let straight = rig.mono(&input[..BAR]);
    rig.change(PATTERN, slot("Half-time"));
    let slowed = rig.mono(&input[BAR..]);
    assert!((straight[BAR / 2] * RAMP_SCALE - (BAR / 2) as f32).abs() < 1.0);
    let slope = (slowed[BAR * 9 / 10] - slowed[BAR / 10]) / (BAR * 8 / 10) as f32 * RAMP_SCALE;
    assert!((slope - 0.5).abs() < 0.01, "slope {slope}");
}

#[test]
fn an_empty_blob_is_the_factory_bank_and_saves_as_empty() {
    let bank = StutterPatterns::from_blob(&StateBlob::default()).expect("loads");
    assert_eq!(bank, StutterPatterns::factory());
    assert_eq!(bank.patterns().len(), PATTERN_COUNT);
    assert_eq!(
        unity_slot() as usize,
        PATTERN_DEFAULT,
        "new instances change nothing"
    );
    assert_eq!(bank.to_blob(), StateBlob::default());
    for pattern in bank.patterns() {
        assert!(curve_problem(&pattern.volume).is_none());
        assert!(curve_problem(&pattern.time).is_none());
    }
}

#[test]
fn edited_patterns_round_trip_and_short_banks_fill_from_the_factory() {
    let mut bank = StutterPatterns::factory();
    assert!(bank.set(15, Some(vec![[0.0, 0.2], [0.5, 1.0], [1.0, 0.2]]), None));
    assert!(!bank.set(PATTERN_COUNT, None, None));
    let blob = bank.to_blob();
    assert!(!blob.0.is_empty());
    assert_eq!(StutterPatterns::from_blob(&blob).expect("loads"), bank);

    let short = br#"{"patterns":[{"volume":[[0,0.5],[1,0.5]],"time":[[1,1],[0,0],[0.5,"x"]]}]}"#;
    let error = StutterPatterns::from_blob(&StateBlob(short.to_vec()));
    assert!(error.is_err(), "a string point is not a number");
    let short = br#"{"patterns":[{"volume":[[0,0.5],[1,0.5]],"time":[[1,1],[0,0],[0.5,7]]}]}"#;
    let loaded = StutterPatterns::from_blob(&StateBlob(short.to_vec())).expect("loads");
    let first = loaded.get(0).expect("a first pattern");
    assert_eq!(first.volume, vec![[0.0, 0.5], [1.0, 0.5]]);
    assert_eq!(first.time, vec![[0.0, 0.0], [0.5, 1.0], [1.0, 1.0]]);
    assert_eq!(loaded.get(1), StutterPatterns::factory().get(1));

    let garbage = StutterPatterns::from_blob(&StateBlob(b"not json".to_vec()));
    assert!(garbage.is_err());
}

#[test]
fn curve_problems_name_the_fault() {
    assert!(curve_problem(&[[0.0, 0.0]]).is_some_and(|text| text.contains("2 to 64")));
    assert!(curve_problem(&[[0.0, 0.0], [1.0, 2.0]]).is_some_and(|text| text.contains("outside")));
    assert!(curve_problem(&[[0.5, 0.0], [0.2, 1.0]]).is_some_and(|text| text.contains("falls")));
    assert!(curve_problem(&[[0.0, 0.0], [0.5, 0.0], [0.5, 1.0], [1.0, 1.0]]).is_none());
}

#[test]
fn the_editor_curves_read_and_write_the_selected_pattern() {
    let pattern = slot("Tape stop");
    let value = move |id: ParamId| if id == ParamId(PATTERN) { pattern } else { 0.0 };
    let [(volume_read, volume_write), (time_read, time_write)] = lanes();
    let factory = StutterPatterns::factory();
    let tape = factory.get(pattern as usize).expect("tape stop");
    assert_eq!(volume_read(&[], &value), tape.volume);
    assert_eq!(time_read(&[], &value), tape.time);

    let drawn = [[0.0, 0.0], [0.5, 0.25], [1.0, 0.5]];
    let blob = time_write(&[], &value, &drawn).expect("a valid curve saves");
    assert_eq!(time_read(&blob, &value), drawn.to_vec());
    assert_eq!(volume_read(&blob, &value), tape.volume);
    assert!(volume_write(&blob, &value, &[[0.0, 0.0]]).is_none());

    let created = super::stutter::factory()
        .create(&ProcessorState {
            params: Vec::new(),
            blob: StateBlob(blob.clone()),
            chain: None,
        })
        .expect("an edited bank loads");
    let mut controller = created.controller;
    assert_eq!(controller.save_blob(), Some(StateBlob(blob)));
}

/// The slot a test silences, and the key that plays it from the default
/// base note.
const SILENT: usize = PATTERN_COUNT - 1;
const SILENT_KEY: u8 = BASE_NOTE_DEFAULT as u8 + SILENT as u8;
/// Where notes land: inside a block, never on its edge.
const NOTE_AT: usize = 1_000;
const RELEASE_AT: usize = 30_000;
/// Frames after a switch by which its crossfade has finished.
const SETTLED: usize = 200;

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

fn on(frame: usize, key: u8) -> (usize, EventKind) {
    (frame, EventKind::NoteOn(note(key, 1.0)))
}

fn off(frame: usize, key: u8) -> (usize, EventKind) {
    (frame, EventKind::NoteOff(note(key, 0.0)))
}

/// The key that plays the factory pattern called `name`.
fn key_of(name: &str) -> u8 {
    BASE_NOTE_DEFAULT as u8 + slot(name) as u8
}

/// A rig on the default unity slot whose last slot is silent, with `params`
/// loaded.
fn silent_rig(params: &[(u32, f64)]) -> Rig {
    let mut bank = StutterPatterns::factory();
    assert!(bank.set(SILENT, Some(vec![[0.0, 0.0], [1.0, 0.0]]), None));
    let mut state = ProcessorState {
        params: Vec::new(),
        blob: bank.to_blob(),
        chain: None,
    };
    for (id, value) in params {
        state.set_param(ParamId(*id), Some(*value));
    }
    let instance = factory().create(&state).expect("creates");
    Rig::from_processor(instance.processor, SAMPLE_RATE)
}

fn all_near(samples: &[f32], level: f32) -> bool {
    samples.iter().all(|sample| (sample - level).abs() < 1.0e-6)
}

#[test]
fn a_note_switches_on_its_exact_frame_and_its_release_returns() {
    let level = 0.5;
    let input = vec![level; RELEASE_AT * 2];
    let mut rig = silent_rig(&[(SMOOTH, 0.0)]);
    let events = [on(NOTE_AT, SILENT_KEY), off(RELEASE_AT, SILENT_KEY)];
    let output = rig.mono_events(&input, &events);
    assert!(
        all_near(&output[..NOTE_AT], level),
        "untouched before the note"
    );
    assert!(
        output[NOTE_AT] < level - 1.0e-4,
        "the fade starts on the note's frame: {}",
        output[NOTE_AT]
    );
    let fade = &output[NOTE_AT..NOTE_AT + SETTLED];
    assert!(
        fade.windows(2).all(|pair| pair[1] <= pair[0]),
        "a clean fade"
    );
    assert!(all_near(&output[NOTE_AT + SETTLED..RELEASE_AT], 0.0));
    assert!(output[RELEASE_AT] > 1.0e-4, "the release is heard at once");
    assert!(all_near(&output[RELEASE_AT + SETTLED..], level));
}

#[test]
fn switching_patterns_by_note_does_not_click() {
    // A sine's own largest step, as in the smoothing test; Smooth at 0 leaves
    // only the switch crossfade.
    let (freq, level) = (232.5, 0.5);
    let natural = 2.0 * std::f32::consts::PI * freq / SAMPLE_RATE as f32 * level;
    let input = sine(freq, level, BAR * 2);
    for name in ["Quarter repeat", "Reverse tail", "Tape stop", "Gate 1-16"] {
        for smooth in [0.0, SMOOTH_DEFAULT] {
            let mut rig = silent_rig(&[(SMOOTH, smooth)]);
            let key = key_of(name);
            // Peaks of the sine, so a hard cut would jump by the full level.
            let (at, back) = (BAR / 2 + 51, BAR + BAR / 3 + 51);
            let output = rig.mono_events(&input, &[on(at, key), off(back, key)]);
            assert_finite(&output);
            for (from, label) in [(at, "switch"), (back, "release")] {
                let step = max_step(&output[from - 2..from + SETTLED]);
                assert!(
                    step < natural * 2.5,
                    "{name}, smooth {smooth}, {label}: step {step}, sine {natural}"
                );
            }
        }
    }
}

#[test]
fn with_no_notes_in_range_the_pattern_parameter_plays() {
    let input = ramp(BAR * 2);
    let mut plain = hard_rig(slot("Half-time"));
    let expected = plain.mono(&input);
    let mut noted = hard_rig(slot("Half-time"));
    let below = BASE_NOTE_DEFAULT as u8 - 1;
    let above = BASE_NOTE_DEFAULT as u8 + PATTERN_COUNT as u8;
    let events = [on(NOTE_AT, below), on(NOTE_AT, above), off(BAR, below)];
    assert_eq!(noted.mono_events(&input, &events), expected);
}

#[test]
fn the_base_note_moves_the_keys_and_the_newest_note_wins() {
    let level = 0.5;
    let base = 36.0;
    let input = vec![level; RELEASE_AT * 2];
    let mut rig = silent_rig(&[(SMOOTH, 0.0), (BASE_NOTE, base)]);
    let silent = base as u8 + SILENT as u8;
    let unity = base as u8 + PATTERN_DEFAULT as u8;
    // The silent key, then a unity key over it, then the unity key lets go.
    let events = [
        on(NOTE_AT, silent),
        on(RELEASE_AT / 2, unity),
        off(RELEASE_AT, unity),
    ];
    let output = rig.mono_events(&input, &events);
    assert!(all_near(&output[NOTE_AT + SETTLED..RELEASE_AT / 2], 0.0));
    assert!(all_near(
        &output[RELEASE_AT / 2 + SETTLED..RELEASE_AT],
        level
    ));
    assert!(all_near(&output[RELEASE_AT + SETTLED..], 0.0), "falls back");
}

#[test]
fn latch_keeps_the_slot_until_all_notes_off() {
    let level = 0.5;
    let input = vec![level; RELEASE_AT * 2];
    let mut rig = silent_rig(&[(SMOOTH, 0.0), (LATCH, 1.0)]);
    let events = [
        on(NOTE_AT, SILENT_KEY),
        off(NOTE_AT + SETTLED, SILENT_KEY),
        (RELEASE_AT, EventKind::AllNotesOff),
    ];
    let output = rig.mono_events(&input, &events);
    assert!(all_near(&output[NOTE_AT + SETTLED..RELEASE_AT], 0.0));
    assert!(all_near(&output[RELEASE_AT + SETTLED..], level));
}

#[test]
fn velocity_sets_the_mix_when_asked() {
    let level = 0.5;
    let input = vec![level; RELEASE_AT];
    for (velocity_mix, expected) in [(0.0, 0.0), (1.0, level * 0.75)] {
        let mut rig = silent_rig(&[(SMOOTH, 0.0), (VELOCITY, velocity_mix)]);
        let soft = (NOTE_AT, EventKind::NoteOn(note(SILENT_KEY, 0.25)));
        let output = rig.mono_events(&input, &[soft]);
        assert!(
            all_near(&output[NOTE_AT + SETTLED..], expected),
            "velocity mix {velocity_mix}: {}",
            output[NOTE_AT + SETTLED]
        );
    }
}

#[test]
fn restart_starts_the_pattern_on_the_note() {
    let input = ramp(BAR * 2);
    let at = BAR / 3 + 17;
    let half = key_of("Half-time");
    for (hold, expected) in [
        // Restarted, the read head sits on the note and moves at half speed.
        (HOLD_RESTART, at as f32 + (SETTLED * 5) as f32 / 2.0),
        // Following the bar, it reads half way between the bar start and now.
        (HOLD_FOLLOW, (at + SETTLED * 5) as f32 / 2.0),
    ] {
        let mut rig = hard_rig(unity_slot());
        rig.set(HOLD, hold as f64);
        let output = rig.mono_events(&input, &[on(at, half)]);
        let got = output[at + SETTLED * 5] * RAMP_SCALE;
        assert!(
            (got - expected).abs() < 2.0,
            "hold {hold}: {got} against {expected}"
        );
    }
}

/// Run with `cargo test -p studio-plugin --release -- --ignored stutter_cpu`.
#[test]
#[ignore = "benchmark"]
fn stutter_cpu_benchmark() {
    let seconds = 60.0;
    let frames = (SAMPLE_RATE as f64 * seconds) as usize;
    let input = noise(0.5, frames, 3);
    let mut rig = Rig::new(&factory());
    rig.set(PATTERN, slot("Build roll"));
    let started = Instant::now();
    let output = rig.mono(&input);
    let elapsed = started.elapsed().as_secs_f64();
    assert_finite(&output);
    println!(
        "stutter: {seconds} s of stereo audio in {elapsed:.3} s, {:.0}x real time, {:.1} ns per frame",
        seconds / elapsed,
        elapsed * 1.0e9 / frames as f64
    );
}
