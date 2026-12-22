use super::bank::{Lane, SlacklineBank};
use super::config::*;
use super::controller::factory;
use super::curve::{Curve, CurvePoint, curve_problem};
use super::edit::{add_point, bend_segment, move_point, remove_point, snap};
use super::factory_curves::{Named, TIME, VOLUME};
use crate::builtin::test_support::*;
use crate::param::ParamId;
use crate::processor::{EventKind, NoteEvent, TransportInfo};
use crate::registry::{Controller, ProcessorFactory, Readout, SlotReadout};
use crate::state::{ProcessorState, StateBlob};

/// One 4/4 bar at the fallback 120 BPM.
const BAR: usize = 96_000;
const FLAT: [CurvePoint; 2] = [[0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
const SILENT: [CurvePoint; 2] = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
/// Frames after a switch by which its fades have finished.
const SETTLED: usize = 400;

fn slot(bank: &[Named], name: &str) -> f64 {
    bank.iter()
        .position(|(label, _)| *label == name)
        .expect("factory slot exists") as f64
}

fn time(name: &str) -> f64 {
    slot(&TIME, name)
}

fn volume(name: &str) -> f64 {
    slot(&VOLUME, name)
}

/// A rig and its controller, with `params` loaded over `bank`.
fn loaded(bank: &SlacklineBank, params: &[(u32, f64)]) -> (Rig, Box<dyn Controller>) {
    let mut state = ProcessorState {
        params: Vec::new(),
        blob: bank.to_blob(),
        chain: None,
    };
    for (id, value) in params {
        state.set_param(ParamId(*id), Some(*value));
    }
    let instance = factory().create(&state).expect("creates");
    let rig = Rig::from_processor(instance.processor, SAMPLE_RATE);
    (rig, instance.controller)
}

fn plays(controller: &dyn Controller) -> SlotReadout {
    match controller.readout() {
        Some(Readout::Slots(plays)) => Some(plays),
        _ => None,
    }
    .expect("a slot readout")
}

fn rig(params: &[(u32, f64)]) -> Rig {
    loaded(&SlacklineBank::factory(), params).0
}

/// Largest step between neighbouring samples.
fn max_step(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0, |most, pair| most.max((pair[1] - pair[0]).abs()))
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

fn on(frame: usize, key: u8) -> (usize, EventKind) {
    (frame, EventKind::NoteOn(note(key, 1.0)))
}

fn off(frame: usize, key: u8) -> (usize, EventKind) {
    (frame, EventKind::NoteOff(note(key, 0.0)))
}

fn time_key(name: &str) -> u8 {
    TIME_KEY_DEFAULT as u8 + time(name) as u8
}

#[test]
fn zero_offset_is_bit_identical() {
    let mut rig = Rig::new(&factory());
    assert_eq!(rig.latency(), 0);
    let left = noise(0.5, BAR * 2, 7);
    let right = sine(330.0, 0.4, BAR * 2);
    let [out_left, out_right] = rig.run(&left, &right);
    assert!(
        out_left == left && out_right == right,
        "a new instance changes nothing"
    );

    // The live half of a slot that shifts time later on is untouched too.
    let mut rig = self::rig(&[(TIME_SLOT, time("Reverse tail"))]);
    let [out, _] = rig.run(&left, &right);
    assert!(out[..BAR / 2] == left[..BAR / 2]);
    assert!(out[BAR / 2 + SETTLED..BAR] != left[BAR / 2 + SETTLED..BAR]);
}

#[test]
fn half_time_plays_an_octave_down_and_clean() {
    let input = sine(1_000.0, 0.5, BAR * 4);
    // Four bars is where a coarse read position would be heard as noise.
    for (length, bars) in [(1.0, 1), (3.0, 4)] {
        let mut rig = rig(&[(TIME_SLOT, time("Half-time")), (LENGTH, length)]);
        let output = rig.mono(&input);
        let body = &output[bars * BAR - BAR / 2..][..BAR / 2 - SETTLED];
        let pitch = peak_frequency(body, 500.0, 100);
        assert!((pitch - 500.0).abs() < 0.1, "{bars} bars: {pitch} Hz");
        // Everything that is not the tone.
        let expected = sine(500.0, 1.0, body.len());
        let quadrature: Vec<f32> = (0..body.len())
            .map(|n| (std::f32::consts::TAU * 500.0 * n as f32 / SAMPLE_RATE as f32).cos())
            .collect();
        let project = |tone: &[f32]| {
            2.0 * body.iter().zip(tone).map(|(a, b)| a * b).sum::<f32>() / body.len() as f32
        };
        let (a, b) = (project(&expected), project(&quadrature));
        let rest: Vec<f32> = body
            .iter()
            .zip(expected.iter().zip(&quadrature))
            .map(|(out, (sin, cos))| out - a * sin - b * cos)
            .collect();
        let noise = gain_db(body, &rest);
        assert!(noise < -60.0, "{bars} bars: residue {noise} dB");
    }
}

#[test]
fn speeds_follow_the_slope_of_the_curve() {
    for (name, ratio) in [
        ("Two-thirds speed", 2.0 / 3.0),
        ("Quarter speed", 0.25),
        ("Double time", 2.0),
    ] {
        let mut rig = rig(&[(TIME_SLOT, time(name))]);
        let output = rig.mono(&sine(600.0, 0.5, BAR * 2));
        let body = &output[BAR + SETTLED..BAR + BAR / 2 - SETTLED];
        let pitch = peak_frequency(body, 600.0 * ratio, 100);
        assert!((pitch / 600.0 - ratio).abs() < 1.0e-3, "{name}: {pitch} Hz");
    }
}

#[test]
fn reverse_plays_the_same_samples_backwards() {
    let input = noise(0.5, BAR, 3);
    let mut rig = rig(&[(TIME_SLOT, time("Reverse tail"))]);
    let output = rig.mono(&input);
    let middle = BAR / 2;
    for ahead in [SETTLED, 10_000, BAR / 2 - 1] {
        let (out, dry) = (output[middle + ahead], input[middle - ahead]);
        assert!((out - dry).abs() < 1.0e-3, "{ahead}: {out} against {dry}");
    }
}

#[test]
fn a_tape_stop_slows_to_a_standstill() {
    let mut rig = rig(&[(TIME_SLOT, time("Tape stop"))]);
    // The volume slot stays full, so the last samples are the held one.
    let output = rig.mono(&sine(220.0, 0.5, BAR));
    let moving = |from: usize| max_step(&output[from..from + 500]);
    assert!(moving(BAR / 10) > 5.0 * moving(BAR * 9 / 10));
    assert!(moving(BAR - 500) < 2.0e-4, "{}", moving(BAR - 500));
}

#[test]
fn repeats_play_the_same_slice_again() {
    let input = noise(0.5, BAR, 5);
    let mut rig = rig(&[(TIME_SLOT, time("Repeat quarters"))]);
    let output = rig.mono(&input);
    let beat = BAR / 4;
    for repeat in 1..4 {
        let slice = &output[repeat * beat + SETTLED..(repeat + 1) * beat];
        assert!(slice == &input[SETTLED..beat], "repeat {repeat}");
    }
}

#[test]
fn four_bars_can_be_read_back_at_slow_tempos() {
    // Quarter speed over four bars reads up to three bars back.
    let mut rig = rig(&[(TIME_SLOT, time("Quarter speed")), (LENGTH, 3.0)]);
    rig.transport.tempo = 60.0;
    let bar = BAR * 2;
    let output = rig.mono(&vec![0.5; bar * 4]);
    assert!((output[bar * 4 - 10] - 0.5).abs() < 1.0e-6);
}

/// The most two neighbouring samples may differ by at a switch of a sine:
/// its own steepest step, doubled for the two heads of a crossfade and
/// raised by the slope of the fade itself.
fn step_bound(freq: f32, level: f32) -> f32 {
    let natural = std::f32::consts::TAU * freq / SAMPLE_RATE as f32 * level;
    let fade = 2.0 * level / (SWITCH_FADE_MS as f32 / 1_000.0 * SAMPLE_RATE as f32);
    2.0 * natural + fade
}

#[test]
fn switching_slots_by_note_or_parameter_never_clicks() {
    let (freq, level) = (232.5, 0.5);
    let input = sine(freq, level, BAR * 2);
    let bound = step_bound(freq, level);
    let settings: [&[(u32, f64)]; 2] = [&[], &[(CROSSFADE, 0.0), (ATTACK, 0.0), (RELEASE, 0.0)]];
    for name in ["Half-time", "Tape stop", "Reverse beats", "Scratch"] {
        for params in settings {
            // Peaks of the sine, so a hard cut would jump by the full level.
            let (at, back) = (BAR / 3 + 51, BAR + BAR / 3 + 51);
            let events = [on(at, time_key(name)), off(back, time_key(name))];
            let output = rig(params).mono_events(&input, &events);
            for from in [at, back] {
                let step = max_step(&output[from - 2..from + SETTLED]);
                assert!(step < bound, "{name} by note: {step} over {bound}");
            }
            let mut rig = rig(params);
            let mut output = rig.mono(&input[..at]);
            rig.change(TIME_SLOT, time(name));
            rig.change(VOLUME_SLOT, volume("Cut second half"));
            output.extend(rig.mono(&input[at..BAR / 2 - 100]));
            let step = max_step(&output[at - 2..]);
            assert!(step < bound, "{name} by parameter: {step} over {bound}");
        }
    }
}

#[test]
fn switches_in_the_middle_of_a_fade_do_not_click() {
    let (freq, level) = (232.5, 0.5);
    let input = sine(freq, level, BAR);
    let keys = ["Half-time", "Reverse beats", "Quarter speed", "Straight"].map(time_key);
    let mut events = Vec::new();
    // A new key every 40 frames, far inside the crossfade.
    for step in 0..40 {
        let at = BAR / 3 + step * 40;
        events.push(on(at, keys[step % keys.len()]));
    }
    let output = rig(&[]).mono_events(&input, &events);
    assert_finite(&output);
    // More than two heads overlap, each with its own slope and fade.
    let bound = 3.0 * step_bound(freq, level);
    let step = max_step(&output);
    assert!(step < bound, "{step} over {bound}");
}

#[test]
fn factory_curves_are_valid_and_free_of_clicks() {
    let (freq, level) = (232.5, 0.5);
    let input = sine(freq, level, BAR * 2);
    let bank = SlacklineBank::factory();
    for (lane, param, names) in [
        (Lane::Time, TIME_SLOT, &TIME),
        (Lane::Volume, VOLUME_SLOT, &VOLUME),
    ] {
        assert_eq!(bank.slots(lane).len(), SLOT_COUNT);
        for (index, points) in bank.slots(lane).iter().enumerate() {
            let name = names.get(index).map_or("spare", |(name, _)| name);
            assert_eq!(curve_problem(points), None, "{name}");
            assert_eq!(points[0][0], 0.0, "{name} starts the cycle");
            assert_eq!(points[points.len() - 1][0], 1.0, "{name} ends the cycle");
            let output = rig(&[(param, index as f64)]).mono(&input);
            assert_finite(&output);
            assert!(peak(&output) <= level * 1.05, "{name} is no louder");
            // The fastest scratch strokes play at about twice the speed.
            let bound = 2.0 * step_bound(freq, level);
            let step = max_step(&output);
            assert!(step < bound, "{name}: {step} over {bound}");
        }
    }
}

#[test]
fn attack_and_release_set_how_fast_the_gate_moves() {
    let gate = volume("Gate quarters");
    let mut rig = rig(&[(VOLUME_SLOT, gate), (ATTACK, 10.0), (RELEASE, 50.0)]);
    let output = rig.mono(&vec![1.0; BAR]);
    let crossing = |from: usize, open: bool| {
        output[from..]
            .iter()
            .position(|sample| if open { *sample >= 1.0 } else { *sample <= 0.0 })
            .expect("the gate arrives")
    };
    let (beat, ms) = (BAR / 4, SAMPLE_RATE as usize / 1_000);
    assert!(crossing(beat / 2, false).abs_diff(50 * ms) <= 2);
    assert!(crossing(beat, true).abs_diff(10 * ms) <= 2);
}

#[test]
fn the_808_pump_ducks_every_beat_and_comes_back() {
    let output = rig(&[(VOLUME_SLOT, volume("808 pump"))]).mono(&vec![1.0; BAR]);
    let beat = BAR / 4;
    for start in (0..BAR).step_by(beat) {
        assert!(output[start + 300] < 0.05, "ducks on the kick");
        assert!(output[start + beat - 100] > 0.99, "back before the next");
    }
}

#[test]
fn both_envelopes_switch_on_their_own_keys() {
    let input = vec![0.5; BAR];
    let mut bank = SlacklineBank::factory();
    assert!(bank.set(Lane::Volume, SLOT_COUNT - 1, SILENT.to_vec()));
    let mute = VOLUME_KEY_DEFAULT as u8 + SLOT_COUNT as u8 - 1;
    let (mut rig, controller) = loaded(&bank, &[(RELEASE, 0.0)]);
    let events = [
        on(1_000, mute),
        on(2_000, time_key("Half-time")),
        off(20_000, mute),
    ];
    let output = rig.mono_events(&input[..20_000 + SETTLED], &events);
    assert!(output[..1_000].iter().all(|sample| *sample == 0.5));
    assert!(output[1_000] < 0.5, "heard on the note's frame");
    // The later time key leaves the volume key in charge of the volume.
    assert!(output[1_000 + SETTLED..20_000].iter().all(|s| *s == 0.0));
    assert!((output[20_000 + SETTLED - 1] - 0.5).abs() < 1.0e-6);
    let plays = plays(controller.as_ref());
    assert_eq!(plays.time.slot, time("Half-time") as usize);
    assert_eq!(plays.volume.slot, 0);
    let expected = (20_000 + SETTLED) as f32 / BAR as f32;
    assert!((plays.time.phase - expected).abs() < 1.0e-4);
}

#[test]
fn latch_restart_and_velocity_shape_what_a_key_does() {
    let input = sine(1_000.0, 0.5, BAR);
    let key = time_key("Half-time");
    let at = BAR / 3 + 17;
    // Restarted, the read head leaves live playback on the note's frame.
    let mut restarted = rig(&[(HOLD, 1.0)]);
    let output = restarted.mono_events(&input, &[on(at, key)]);
    let delay = (SETTLED * 2) as f32 / 2.0;
    let from = at + SETTLED * 2;
    let expected = input[from - delay as usize];
    assert!((output[from] - expected).abs() < 0.01);

    let dc = vec![0.5; BAR / 4];
    let mut bank = SlacklineBank::factory();
    assert!(bank.set(Lane::Volume, 0, FLAT.to_vec()));
    assert!(bank.set(Lane::Volume, 1, SILENT.to_vec()));
    let mute = VOLUME_KEY_DEFAULT as u8 + 1;
    let (mut latched, _) = loaded(&bank, &[(LATCH, 1.0)]);
    let events = [
        on(1_000, mute),
        off(2_000, mute),
        (10_000, EventKind::AllNotesOff),
    ];
    let output = latched.mono_events(&dc, &events);
    assert!(output[1_000 + SETTLED..10_000].iter().all(|s| *s == 0.0));
    assert_eq!(output[10_000 + SETTLED], 0.5);

    let (mut soft, _) = loaded(&bank, &[(VELOCITY, 1.0)]);
    let events = [(1_000, EventKind::NoteOn(note(mute, 0.25)))];
    let output = soft.mono_events(&dc, &events);
    assert!((output[1_000 + SETTLED] - 0.375).abs() < 1.0e-6);
}

#[test]
fn a_new_blob_reaches_the_running_processor_without_a_click() {
    let (freq, level) = (232.5, 0.5);
    let input = sine(freq, level, BAR * 2);
    let (mut rig, mut controller) = loaded(&SlacklineBank::factory(), &[]);
    let mut output = rig.mono(&input[..BAR]);
    let mut bank = SlacklineBank::factory();
    assert!(bank.set(Lane::Time, 0, vec![[0.0, 0.5, 0.0], [1.0, 0.5, 0.0]]));
    assert!(controller.load_blob(&bank.to_blob()));
    assert_eq!(controller.save_blob(), Some(bank.to_blob()));
    output.extend(rig.mono(&input[BAR..]));
    // Half a bar late, from a buffer that kept what came before the edit.
    let at = BAR + SETTLED;
    assert_eq!(output[at..at + 1_000], input[at - BAR / 2..][..1_000]);
    assert!(max_step(&output) < step_bound(freq, level));
    assert!(!controller.load_blob(&StateBlob(b"not json".to_vec())));
}

#[test]
fn hostile_transport_and_input_stay_finite() {
    let mut rig = rig(&[(TIME_SLOT, time("Scratch")), (LENGTH, 3.0)]);
    let mut input = sine(440.0, 0.5, BLOCK);
    input[3] = f32::NAN;
    input[9] = f32::INFINITY;
    let tempos = [120.0, 30.0, 522.0, 1.0e9, f64::NAN, 0.0, -5.0, 10.0];
    for block in 0..2_000 {
        rig.transport = TransportInfo {
            playing: true,
            tempo: tempos[block % tempos.len()],
            position_beats: if block % 7 == 3 {
                f64::NAN
            } else {
                block as f64 * 0.05
            },
            beats_per_bar: (block % 9) as u8,
        };
        let output = rig.mono(&input);
        assert_finite(&output);
        assert!(peak(&output) < 0.8, "block {block}");
    }
}

#[test]
fn free_trigger_starts_with_playback_and_bar_follows_the_song() {
    for (trigger, expected) in [(TRIGGER_BAR, 0.5), (TRIGGER_FREE, 0.0)] {
        let (mut rig, controller) = loaded(&SlacklineBank::factory(), &[(TRIGGER, trigger as f64)]);
        rig.transport = TransportInfo {
            playing: true,
            tempo: 120.0,
            position_beats: 2.0,
            beats_per_bar: 4,
        };
        rig.mono(&vec![0.0; BLOCK]);
        let plays = plays(controller.as_ref());
        let block = BLOCK as f32 / BAR as f32;
        assert!((plays.time.phase - expected - block).abs() < 1.0e-4);
    }
}

#[test]
fn blobs_hold_only_the_changed_slots() {
    let factory = SlacklineBank::factory();
    assert_eq!(factory.to_blob(), StateBlob::default());
    let mut bank = factory.clone();
    let drawn = vec![[0.0, 1.0, 0.0], [0.5, 0.25, 0.5], [1.0, 1.0, -1.0]];
    assert!(bank.set(Lane::Time, 35, drawn.clone()));
    assert!(!bank.set(Lane::Time, SLOT_COUNT, drawn.clone()));
    assert!(!bank.set(Lane::Volume, 0, vec![[0.0, 1.0, 0.0]]));
    let blob = bank.to_blob();
    assert_eq!(
        String::from_utf8_lossy(&blob.0),
        r#"{"version":1,"time":{"35":[[0.0,1.0,0.0],[0.5,0.25,0.5],[1.0,1.0,-1.0]]}}"#
    );
    let read = SlacklineBank::from_blob(&blob).expect("loads");
    assert_eq!(read, bank);
    assert_eq!(read.slots(Lane::Time)[35], drawn);
    assert!(bank.restore(Lane::Time, 35));
    assert_eq!(bank, factory);

    let messy = br#"{"volume":{"2":[[1,5,0],[0,0.5,9]],"3":[[0,0,0]],"99":[[0,0,0],[1,1,0]]}}"#;
    let read = SlacklineBank::from_blob(&StateBlob(messy.to_vec())).expect("loads");
    assert_eq!(
        read.slots(Lane::Volume)[2],
        [[0.0, 0.5, 1.0], [1.0, 1.0, 0.0]]
    );
    assert_eq!(read.slots(Lane::Volume)[3], factory.slots(Lane::Volume)[3]);
    assert!(SlacklineBank::from_blob(&StateBlob(b"no".to_vec())).is_err());
}

#[test]
fn tension_bends_a_segment_and_keeps_its_ends() {
    let curve = |tension| Curve::new(&[[0.0, 0.0, 0.0], [1.0, 1.0, tension]]);
    assert_eq!(curve(0.0).value(0.5), 0.5);
    assert!(curve(0.5).value(0.5) < 0.2, "positive starts slow");
    assert!(curve(-0.5).value(0.5) > 0.7, "negative starts fast");
    for tension in [-1.0, -0.3, 0.3, 1.0] {
        assert_eq!(curve(tension).value(0.0), 0.0);
        assert_eq!(curve(tension).value(1.0), 1.0);
    }
}

#[test]
fn curve_problems_name_the_fault() {
    let says = |points: &[CurvePoint], text: &str| {
        assert!(curve_problem(points).is_some_and(|problem| problem.contains(text)));
    };
    says(&[[0.0, 0.0, 0.0]], "2 to 64");
    says(&[[0.0, 0.0, 0.0], [1.0, 2.0, 0.0]], "outside 0 to 1");
    says(&[[0.0, 0.0, 0.0], [1.0, 1.0, 2.0]], "tension 2");
    says(&[[0.0, f32::NAN, 0.0], [1.0, 1.0, 0.0]], "outside 0 to 1");
    says(&[[0.5, 0.0, 0.0], [0.2, 1.0, 0.0]], "x falls");
    assert_eq!(curve_problem(&FLAT), None);
}

#[test]
fn edits_keep_the_curve_valid() {
    let line = [[0.0, 0.0, 0.0], [1.0, 1.0, 0.4]];
    let (three, index) = add_point(&line, [0.5, 0.2]).expect("room");
    assert_eq!((index, three[1]), (1, [0.5, 0.2, 0.4]));
    assert_eq!(move_point(&three, 1, [3.0, -1.0])[1], [1.0, 0.0, 0.4]);
    assert_eq!(move_point(&three, 2, [0.1, 0.5])[2], [1.0, 0.5, 0.4]);
    assert_eq!(remove_point(&three, 1).len(), 2);
    assert_eq!(remove_point(&three, 0).len(), 3, "the ends stay");
    assert_eq!(bend_segment(&three, 1, 7.0)[1][2], 1.0);
    assert_eq!(bend_segment(&three, 0, 0.5), three);
    let (edge, index) = add_point(&line, [1.0, 0.3]).expect("room");
    assert_eq!((index, edge[2][0]), (1, 1.0));
    let mut full = line.to_vec();
    while let Some((more, _)) = add_point(&full, [0.5, 0.5]) {
        full = more;
    }
    assert_eq!(full.len(), MAX_POINTS);
    for points in [&three, &edge, &full] {
        assert_eq!(curve_problem(points), None);
    }
    assert_eq!(snap(0.3, Some(4)), 0.25);
    assert_eq!(snap(f32::NAN, None), 0.0);
}

/// Run with `cargo test -p studio-plugin --release --lib slackline_cpu --
/// --ignored --nocapture`.
#[test]
#[ignore = "benchmark"]
fn slackline_cpu_benchmark() {
    let input = noise(0.5, SAMPLE_RATE as usize * 60, 3);
    for name in ["Straight", "Half-time", "Build roll", "Scratch"] {
        let mut rig = rig(&[(TIME_SLOT, time(name)), (VOLUME_SLOT, volume("808 pump"))]);
        let started = std::time::Instant::now();
        assert_finite(&rig.mono(&input));
        let nanos = started.elapsed().as_nanos() as f64 / input.len() as f64;
        println!("slackline {name}: {nanos:.1} ns per frame");
    }
}
