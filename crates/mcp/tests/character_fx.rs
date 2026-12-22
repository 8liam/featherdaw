#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Character effects in headless mode: each is added to a mixer insert, set
//! up and rendered, and the render must differ from the dry one.

mod common;

use common::{Client, Sandbox};
use serde_json::{Value, json};

/// Mixer insert the test song plays through.
const TRACK: u64 = 1;

/// A synth line on insert 1, one bar long.
fn song(client: &mut Client) {
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth", "mixer_track": TRACK}),
    )["channel"]
        .as_u64()
        .unwrap();
    let pattern = client.call("create_pattern", json!({"length_steps": 16}))["pattern"]
        .as_u64()
        .unwrap();
    let notes: Vec<Value> = [57, 60, 64, 67]
        .iter()
        .enumerate()
        .map(|(index, key)| json!({"start": index * 96, "length": 72, "key": key}))
        .collect();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": notes}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
}

/// Renders the song and returns its samples.
fn render(client: &mut Client, sandbox: &Sandbox, name: &str) -> Vec<i16> {
    let path = sandbox.path(name);
    let rendered = client.call("render_wav", json!({"path": path}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    let peak = rendered["peak"].as_f64().unwrap();
    assert!(peak.is_finite() && peak > 0.0, "{rendered}");
    hound::WavReader::open(&path)
        .unwrap()
        .samples::<i16>()
        .map(Result::unwrap)
        .collect()
}

/// Mean absolute difference of two renders, in 16-bit steps.
fn difference(dry: &[i16], wet: &[i16]) -> f64 {
    let total: f64 = dry
        .iter()
        .zip(wet)
        .map(|(a, b)| f64::from((i32::from(*a) - i32::from(*b)).abs()))
        .sum();
    total / dry.len().min(wet.len()).max(1) as f64
}

fn add_effect(client: &mut Client, processor: &str) -> u64 {
    client.call(
        "add_effect",
        json!({"track": TRACK, "processor": processor}),
    )["slot"]
        .as_u64()
        .unwrap()
}

fn set_param(client: &mut Client, slot: u64, param: u32, value: f64) {
    client.call(
        "set_processor_param",
        json!({"owner": {"owner": "effect", "slot": slot}, "param": param, "value": value}),
    );
}

/// Adds `processor`, sets `params`, renders, and checks the render changed.
fn assert_processes(processor: &str, params: &[(u32, f64)]) {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, processor);
    for (param, value) in params {
        set_param(&mut client, slot, *param, *value);
    }
    let wet = render(&mut client, &sandbox, "wet.wav");
    let changed = difference(&dry, &wet);
    assert!(changed > 20.0, "{processor}: mean change {changed}");
}

#[test]
fn convolver_processes_the_render() {
    assert_processes("openstudio.convolver", &[(2, 0.2), (3, 1.0)]);
}

#[test]
fn waveshaper_processes_the_render() {
    // Fold curve, 12 dB of drive.
    assert_processes("openstudio.waveshaper", &[(0, 3.0), (1, 12.0)]);
}

#[test]
fn crusher_processes_the_render() {
    // 4 bits at 3 kHz.
    assert_processes("openstudio.crusher", &[(0, 4.0), (1, 3_000.0)]);
}

#[test]
fn vocoder_processes_the_render() {
    // 24 bands, minor chord carrier.
    assert_processes("openstudio.vocoder", &[(0, 2.0), (3, 2.0)]);
}

#[test]
fn pitch_shifter_processes_the_render() {
    // Up a fifth.
    assert_processes("openstudio.pitch_shifter", &[(0, 7.0)]);
}

#[test]
fn floorline_processes_the_render() {
    // Split at 80 Hz, 24 dB of drive, hard clip.
    assert_processes("openstudio.floorline", &[(0, 80.0), (2, 24.0), (3, 1.0)]);
}

#[test]
fn tape_processes_the_render() {
    // 15 dB of drive, full wow, roll-off at 4 kHz.
    assert_processes("openstudio.tape", &[(0, 15.0), (2, 1.0), (7, 4_000.0)]);
}

#[test]
fn ducker_processes_the_render() {
    // A 1/8 pump at full depth.
    assert_processes("openstudio.ducker", &[(1, 4.0), (3, 1.0)]);
}

#[test]
fn grit_processes_the_render() {
    // 18 dB of drive into a hard clip at -12 dB.
    assert_processes("openstudio.grit", &[(0, 18.0), (3, 1.0), (4, -12.0)]);
}

#[test]
fn deesser_processes_the_render() {
    // Listen plays only the band over 3 kHz.
    assert_processes("openstudio.deesser", &[(0, 3_000.0), (4, 1.0)]);
}

#[test]
fn doubler_processes_the_render() {
    // Four voices, doubles only.
    assert_processes("openstudio.doubler", &[(0, 4.0), (4, 1.0)]);
}

#[test]
fn formant_shifter_processes_the_render() {
    // Formants up 7 semitones, pitch kept.
    assert_processes("openstudio.formant", &[(0, 7.0)]);
}

#[test]
fn formant_shifter_is_listed_and_set_by_name() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let processors = client.call("list_processors", json!({"kind": "effect"}));
    assert!(
        processors.to_string().contains("openstudio.formant"),
        "formant shifter not listed"
    );
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, "openstudio.formant");
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    for (name, value) in [("Pitch", -12.0), ("Throat", 0.5), ("Mode", 1.0)] {
        let id = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name}: {params}"))["id"]
            .as_u64()
            .unwrap();
        set_param(&mut client, slot, id as u32, value);
    }
    let after = client.call("get_processor_params", json!({"owner": owner}));
    let mode = after["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Mode")
        .unwrap()
        .clone();
    assert_eq!(mode["value"], 1.0, "{after}");
    let wet = render(&mut client, &sandbox, "wet.wav");
    let changed = difference(&dry, &wet);
    assert!(changed > 20.0, "mean change {changed}");
}

#[test]
fn rider_processes_the_render() {
    // Ride everything down towards -40 dB.
    assert_processes("openstudio.rider", &[(0, -40.0), (1, 24.0), (2, 1.0)]);
}

#[test]
fn distortion_thicken_processes_the_render() {
    // Thicken shape, 18 dB of drive.
    assert_processes("openstudio.distortion", &[(0, 4.0), (1, 18.0)]);
}

#[test]
fn grainhaze_pitches_the_render() {
    // Fully wet, up an octave.
    assert_processes("openstudio.grainhaze", &[(4, 12.0), (12, 1.0)]);
}

#[test]
fn grainhaze_freeze_and_pitch_set_by_name_and_render() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let processors = client.call("list_processors", json!({"kind": "effect"}));
    assert!(
        processors.to_string().contains("openstudio.grainhaze"),
        "grain haze not listed"
    );
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, "openstudio.grainhaze");
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let wanted = [("Freeze", 1.0), ("Pitch", 12.0)];
    for (name, value) in wanted {
        let id = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .as_u64()
            .unwrap();
        set_param(&mut client, slot, u32::try_from(id).unwrap(), value);
    }
    let read = client.call("get_processor_params", json!({"owner": owner}));
    for (name, value) in wanted {
        let param = read["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap();
        let got = param["value"].as_f64().unwrap();
        assert!((got - value).abs() < 1.0e-6, "{name}: {param}");
    }
    // Frozen from the first frame, the buffer holds nothing: the half-wet
    // default mix leaves the dry signal at half level.
    let wet = render(&mut client, &sandbox, "wet.wav");
    let changed = difference(&dry, &wet);
    assert!(changed > 20.0, "mean change {changed}");
}

#[test]
fn set_effect_impulse_loads_a_library_file_and_checks_its_input() {
    let sandbox = Sandbox::new();
    let impulse = sandbox.write_tone("Space.wav", 900.0, 0.5, 9.0);
    let outside = sandbox.path("outside.wav");
    common::write_tone(&outside, 440.0, 0.2, 5.0);
    let broken = sandbox.lib().join("Broken.wav");
    std::fs::write(&broken, b"not audio").unwrap();
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, "openstudio.convolver");
    set_param(&mut client, slot, 3, 1.0);

    let loaded = client.call(
        "set_effect_impulse",
        json!({"slot": slot, "file": impulse, "stretch": 1.5}),
    );
    let params = loaded["state"]["params"].as_array().unwrap();
    let choice = params.iter().find(|param| param["id"] == 0).unwrap();
    assert_eq!(choice["display"], "Loaded file", "{loaded}");
    let wet = params.iter().find(|param| param["id"] == 3).unwrap();
    assert_eq!(wet["value"], 1.0, "other parameters keep their values");
    let rendered = render(&mut client, &sandbox, "wet.wav");
    assert!(difference(&dry, &rendered) > 20.0);

    let stretch_only = client.call("set_effect_impulse", json!({"slot": slot, "stretch": 0.5}));
    assert!(stretch_only["state"]["params"].is_array(), "{stretch_only}");

    let errors = [
        (
            json!({"slot": slot, "file": outside}),
            "outside the library",
        ),
        (
            json!({"slot": slot, "file": broken}),
            "impulse could not be loaded",
        ),
        (json!({"slot": slot, "stretch": 3.0}), "stretch 3"),
        (json!({"slot": slot}), "give file, stretch or both"),
    ];
    for (args, expected) in errors {
        let error = client.try_call("set_effect_impulse", args).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    let reverb = add_effect(&mut client, "openstudio.reverb");
    let error = client
        .try_call(
            "set_effect_impulse",
            json!({"slot": reverb, "stretch": 1.0}),
        )
        .unwrap_err();
    assert!(error.contains("not openstudio.convolver"), "{error}");
}

/// The id of the parameter called `name` in a `get_processor_params` reply.
fn param_id(params: &Value, name: &str) -> Option<u64> {
    params["params"]
        .as_array()?
        .iter()
        .find(|param| param["name"] == name)?["id"]
        .as_u64()
}

/// Adds `processor`, renders at its defaults, sets the parameters added by
/// the effect upgrades by name, and checks the render changed.
fn assert_new_params_process(processor: &str, values: &[(&str, f64)]) {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let slot = add_effect(&mut client, processor);
    let before = render(&mut client, &sandbox, "before.wav");
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    for (name, value) in values {
        let id = param_id(&params, name).unwrap_or_else(|| panic!("{processor} has no {name}"));
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
    }
    let after = render(&mut client, &sandbox, "after.wav");
    let changed = difference(&before, &after);
    assert!(changed > 5.0, "{processor}: mean change {changed}");
}

#[test]
fn delay_upgrades_process_the_render() {
    assert_new_params_process(
        "openstudio.delay",
        &[
            ("Mod depth", 8.0),
            ("Diffusion", 1.0),
            ("Drive", 18.0),
            ("Stereo offset", 0.5),
        ],
    );
}

#[test]
fn eq_band_types_process_the_render() {
    // Peak 2 as a 48 dB band-pass at 1 kHz.
    assert_new_params_process(
        "openstudio.eq",
        &[
            ("Peak 2 type", 5.0),
            ("Peak 2 freq", 1_000.0),
            ("Peak 2 slope", 3.0),
        ],
    );
}

#[test]
fn filter_slots_and_lfo_process_the_render() {
    assert_new_params_process(
        "openstudio.filter",
        &[
            ("Slots", 2.0),
            ("Slot 1 LFO amount", 3.0),
            ("Slot 1 LFO rate", 4.0),
        ],
    );
}

#[test]
fn stereo_upgrades_process_the_render() {
    assert_new_params_process(
        "openstudio.stereo",
        &[
            ("Haas delay", 20.0),
            ("Pan LFO depth", 1.0),
            ("Mid gain", -12.0),
        ],
    );
}

#[test]
fn reverb_upgrades_process_the_render() {
    assert_new_params_process(
        "openstudio.reverb",
        &[("Early", 1.0), ("Late", 0.2), ("Mod depth", 1.0)],
    );
}

#[test]
fn transient_split_and_drive_process_the_render() {
    assert_new_params_process(
        "openstudio.transient",
        &[
            ("Attack", 18.0),
            ("Band", 1.0),
            ("Split", 2_000.0),
            ("Drive", 18.0),
        ],
    );
}

#[test]
fn undertow_macros_process_the_render() {
    assert_new_params_process("openstudio.undertow", &[("Age", 0.6), ("Submerge", 1.0)]);
}

#[test]
fn undertow_submerge_automates_across_the_song() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let slot = add_effect(&mut client, "openstudio.undertow");
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let submerge = param_id(&params, "Submerge").expect("Submerge");
    let open = render(&mut client, &sandbox, "open.wav");

    let lane = client.call("project_snapshot", json!({}))["tracks"][1]["id"]
        .as_u64()
        .unwrap();
    let automation = client.call(
        "create_automation",
        json!({"target": {"target": "processor_param", "owner": owner, "param": submerge},
               "points": [{"time": 0, "value": 0.0}, {"time": 384, "value": 1.0}],
               "place": {"track": lane, "start": 0}}),
    );
    assert_eq!(
        automation["state"]["automation"]["points"], 2,
        "{automation}"
    );
    let swept = render(&mut client, &sandbox, "swept.wav");
    let changed = difference(&open, &swept);
    assert!(changed > 5.0, "mean change {changed}");
}

#[test]
fn dust_deck_tape_and_vinyl_process_the_render() {
    assert_new_params_process(
        "openstudio.dustdeck",
        &[
            ("Tape speed", 0.0),
            ("Wow", 0.6),
            ("Stereo wobble", 0.5),
            ("Crackle", 0.8),
            ("Rumble", 0.5),
        ],
    );
}

#[test]
fn dust_deck_wear_automates_across_the_song() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let slot = add_effect(&mut client, "openstudio.dustdeck");
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let wear = param_id(&params, "Wear").expect("Wear");
    let speed = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Tape speed")
        .expect("Tape speed")
        .clone();
    assert!(
        speed.to_string().contains("3.75 ips"),
        "tape speed lists its choices: {speed}"
    );
    let clean = render(&mut client, &sandbox, "clean.wav");

    let lane = client.call("project_snapshot", json!({}))["tracks"][1]["id"]
        .as_u64()
        .unwrap();
    let automation = client.call(
        "create_automation",
        json!({"target": {"target": "processor_param", "owner": owner, "param": wear},
               "points": [{"time": 0, "value": 0.0}, {"time": 384, "value": 1.0}],
               "place": {"track": lane, "start": 0}}),
    );
    assert_eq!(
        automation["state"]["automation"]["points"], 2,
        "{automation}"
    );
    let worn = render(&mut client, &sandbox, "worn.wav");
    let changed = difference(&clean, &worn);
    assert!(changed > 5.0, "mean change {changed}");
}

#[test]
fn reverb_shimmer_and_cloud_process_the_render() {
    assert_new_params_process(
        "openstudio.reverb",
        &[
            ("Mode", 1.0),
            ("Decay scale", 5.0),
            ("Shimmer", 1.0),
            ("Shimmer pitch", 1.0),
            ("Mix", 0.6),
        ],
    );
}

#[test]
fn reverb_shimmer_settings_read_back_by_label() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let slot = add_effect(&mut client, "openstudio.reverb");
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    for (name, value) in [("Mode", 1.0), ("Shimmer pitch", 2.0), ("Decay scale", 4.0)] {
        let id = param_id(&params, name).unwrap();
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
    }
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let display = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap()["display"]
            .clone()
    };
    assert_eq!(display("Mode"), "Cloud", "{params}");
    assert_eq!(display("Shimmer pitch"), "-12", "{params}");
}

#[test]
fn delay_smear_processes_the_render() {
    assert_new_params_process("openstudio.delay", &[("Smear", 1.0), ("Feedback", 0.8)]);
}

#[test]
fn tideline_bands_process_the_render_in_both_phase_modes() {
    let bands = [
        ("Band 1 Shape", 3.0),
        ("Band 1 Frequency", 120.0),
        ("Band 4 Frequency", 440.0),
        ("Band 4 Dynamics", 1.0),
        ("Band 4 Threshold", -50.0),
        ("Band 4 Range", -18.0),
        ("Band 8 Gain", 6.0),
        ("Band 8 Channel", 1.0),
    ];
    assert_new_params_process("openstudio.tideline", &bands);
    let linear: Vec<(&str, f64)> = bands.into_iter().chain([("Phase", 1.0)]).collect();
    assert_new_params_process("openstudio.tideline", &linear);
}

#[test]
fn plate_processes_the_render() {
    assert_new_params_process(
        "openstudio.plate",
        &[("Decay", 4_000.0), ("Modulation", 0.8), ("Mix", 0.6)],
    );
}

#[test]
fn spring_processes_the_render() {
    assert_new_params_process(
        "openstudio.spring",
        &[("Springs", 3.0), ("Drip", 1.0), ("Mix", 0.6)],
    );
}

#[test]
fn rotary_processes_the_render() {
    assert_new_params_process(
        "openstudio.rotary",
        &[("Fast", 1.0), ("Drive", 12.0), ("Spread", 1.0)],
    );
}

#[test]
fn tremolo_processes_the_render() {
    assert_new_params_process(
        "openstudio.tremolo",
        &[("Shape", 2.0), ("Depth", 1.0), ("Stereo phase", 0.5)],
    );
}

#[test]
fn shimmer_processes_the_render_and_reads_its_pitch_by_label() {
    assert_new_params_process(
        "openstudio.shimmer",
        &[("Pitch", 3.0), ("Amount", 1.0), ("Mix", 0.7)],
    );
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let slot = add_effect(&mut client, "openstudio.shimmer");
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    for (name, value) in [("Pitch", 2.0), ("Freeze", 1.0)] {
        let id = param_id(&params, name).unwrap();
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
    }
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let pitch = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Pitch")
        .unwrap();
    assert_eq!(pitch["display"], "+5", "{params}");
}

#[test]
fn set_stutter_pattern_draws_curves_and_checks_them() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, "openstudio.stutter");
    let unity = render(&mut client, &sandbox, "unity.wav");
    assert!(
        difference(&dry, &unity) < 1.0,
        "the default pattern changes nothing"
    );

    // Pattern 9 is the default; cut its second half.
    let drawn = client.call(
        "set_stutter_pattern",
        json!({"slot": slot, "pattern": 9, "volume": [[0, 1], [0.5, 1], [0.5, 0], [1, 0]]}),
    );
    assert!(drawn["state"]["params"].is_array(), "{drawn}");
    let gated = render(&mut client, &sandbox, "gated.wav");
    assert!(difference(&dry, &gated) > 20.0);
    let slowed = client.call(
        "set_stutter_pattern",
        json!({"slot": slot, "pattern": 9, "time": [[0, 0], [1, 0.5]]}),
    );
    assert!(slowed["state"]["params"].is_array(), "{slowed}");
    let half = render(&mut client, &sandbox, "half.wav");
    assert!(difference(&gated, &half) > 20.0, "the volume curve stays");

    let errors = [
        (
            json!({"slot": slot, "pattern": 0, "volume": [[0, 1], [1, 1]]}),
            "pattern 0",
        ),
        (
            json!({"slot": slot, "pattern": 17, "time": [[0, 0], [1, 1]]}),
            "pattern 17",
        ),
        (
            json!({"slot": slot, "pattern": 1}),
            "give volume, time or both",
        ),
        (
            json!({"slot": slot, "pattern": 1, "time": [[0, 0]]}),
            "2 to 64 points",
        ),
        (
            json!({"slot": slot, "pattern": 1, "volume": [[0, 0], [1, 2]]}),
            "outside 0 to 1",
        ),
        (
            json!({"slot": slot, "pattern": 1, "time": [[0.5, 0], [0.2, 1]]}),
            "x falls",
        ),
    ];
    for (args, expected) in errors {
        let error = client.try_call("set_stutter_pattern", args).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    let reverb = add_effect(&mut client, "openstudio.reverb");
    let error = client
        .try_call(
            "set_stutter_pattern",
            json!({"slot": reverb, "pattern": 1, "time": [[0, 0], [1, 1]]}),
        )
        .unwrap_err();
    assert!(error.contains("not openstudio.stutter"), "{error}");
}

#[test]
fn slackline_slots_are_drawn_switched_and_loaded() {
    // Parameter ids of the time and volume slots.
    const TIME_SLOT: u32 = 0;
    const VOLUME_SLOT: u32 = 1;

    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, "openstudio.slackline");
    let straight = render(&mut client, &sandbox, "straight.wav");
    assert!(difference(&dry, &straight) < 1.0, "slot 1 changes nothing");

    let drawn = client.call(
        "set_stutter_pattern",
        json!({"slot": slot, "pattern": 36, "time": [[0, 1], [1, 0.5]],
               "volume": [[0, 1], [0.5, 1], [0.5, 0], [1, 0, 0.5]]}),
    );
    assert!(drawn["state"]["params"].is_array(), "{drawn}");
    let unpicked = render(&mut client, &sandbox, "unpicked.wav");
    assert!(difference(&dry, &unpicked) < 1.0, "slot 36 is not playing");
    set_param(&mut client, slot, VOLUME_SLOT, 35.0);
    let gated = render(&mut client, &sandbox, "gated.wav");
    assert!(difference(&dry, &gated) > 20.0);
    set_param(&mut client, slot, TIME_SLOT, 35.0);
    let slowed = render(&mut client, &sandbox, "slowed.wav");
    assert!(difference(&gated, &slowed) > 20.0);

    let error = client
        .try_call(
            "set_stutter_pattern",
            json!({"slot": slot, "pattern": 37, "time": [[0, 1], [1, 1]]}),
        )
        .unwrap_err();
    assert!(error.contains("outside 1..=36"), "{error}");
}

#[test]
fn edit_chain_builds_a_parallel_chain_with_a_macro() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, "openstudio.weave");
    let owner = json!({"owner": "effect", "slot": slot});
    let unity = render(&mut client, &sandbox, "unity.wav");
    assert!(
        difference(&dry, &unity) < 1.0,
        "a new chain changes nothing"
    );

    // The dry cable stays, so the crusher runs beside it. Macro 1 runs its
    // bit depth from the top down.
    let edited = client.call(
        "edit_chain",
        json!({"owner": owner, "ops": [
            {"op": "add", "processor": "openstudio.crusher"},
            {"op": "connect", "from": 0, "to": 2},
            {"op": "connect", "from": 2, "to": 1, "gain_db": -3},
            {"op": "map", "macro": 1, "node": 2, "param": 0, "min": 1, "max": 0},
            {"op": "name", "macro": 1, "name": "Grit"},
        ]}),
    );
    assert_eq!(edited["added"], json!([2]), "{edited}");
    let macros = &edited["state"]["chain"]["macros"];
    assert_eq!(macros[0]["name"], "Grit", "{edited}");
    let params = client.call("get_processor_params", json!({"owner": owner}));
    assert_eq!(params["params"][0]["name"], "M1 Grit", "{params}");
    let clean = render(&mut client, &sandbox, "clean.wav");
    set_param(&mut client, slot, 0, 1.0);
    let crushed = render(&mut client, &sandbox, "crushed.wav");
    assert!(difference(&clean, &crushed) > 20.0, "the macro is audible");

    // Macros automate from outside like any parameter.
    client.call(
        "create_automation",
        json!({"target": {"target": "processor_param", "owner": owner, "param": 0}}),
    );

    let errors = [
        (
            json!({"owner": owner, "ops": [{"op": "connect", "from": 2, "to": 2}]}),
            "ops[0]",
        ),
        (
            json!({"owner": owner, "ops": [
                {"op": "remove", "node": 2},
                {"op": "add", "processor": "openstudio.nothing"},
            ]}),
            "openstudio.nothing",
        ),
        (json!({"owner": owner, "ops": [{"op": "solder"}]}), "solder"),
    ];
    for (args, expected) in errors {
        let error = client.try_call("edit_chain", args).unwrap_err();
        assert!(error.contains(expected), "{error}");
    }
    let read = client.call("edit_chain", json!({"owner": owner}));
    assert_eq!(read["nodes"].as_array().unwrap().len(), 3, "{read}");

    let reverb = add_effect(&mut client, "openstudio.reverb");
    let error = client
        .try_call(
            "edit_chain",
            json!({"owner": {"owner": "effect", "slot": reverb}}),
        )
        .unwrap_err();
    assert!(error.contains("openstudio.weave"), "{error}");
}

#[test]
fn a_factory_chain_loads_as_a_preset() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, "openstudio.weave");
    let owner = json!({"owner": "effect", "slot": slot});
    let listed = client.call("list_presets", json!({"processor": "openstudio.weave"}));
    let tape = listed["presets"]
        .as_array()
        .unwrap()
        .iter()
        .find(|preset| preset["name"] == "Attic Tape")
        .unwrap()
        .clone();
    client.call("load_preset", json!({"owner": owner, "preset": tape["id"]}));
    let read = client.call("edit_chain", json!({"owner": owner}));
    assert!(read["nodes"].as_array().unwrap().len() > 3, "{read}");
    let taped = render(&mut client, &sandbox, "tape.wav");
    assert!(difference(&dry, &taped) > 20.0);
}

#[test]
fn routed_notes_switch_reelcut_patterns() {
    // Base note 48, so key 63 plays pattern 16.
    const BASE_NOTE: u32 = 5;
    const BASE: f64 = 48.0;
    const SILENT_KEY: u64 = 63;
    // Stereo 16-bit samples of half a bar at 120 BPM, and a margin for the
    // synth's attack, the crossfade and the release.
    const HALF_BAR: usize = 48_000 * 2;
    const MARGIN: usize = 4_000;

    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    client.call("set_tempo", json!({"bpm": 120.0}));
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, "openstudio.stutter");
    client.call(
        "set_stutter_pattern",
        json!({"slot": slot, "pattern": 16, "volume": [[0, 0], [1, 0]]}),
    );
    set_param(&mut client, slot, BASE_NOTE, BASE);
    let unrouted = render(&mut client, &sandbox, "unrouted.wav");
    assert!(
        difference(&dry, &unrouted) < 1.0,
        "with no notes the default pattern plays"
    );

    // A muted channel on another insert sends a note over the second half.
    let trigger = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth", "mixer_track": 2}),
    )["channel"]
        .as_u64()
        .unwrap();
    for setting in [
        json!({"setting": "note_target", "value": TRACK}),
        json!({"setting": "muted", "value": true}),
    ] {
        client.call(
            "set_channel",
            json!({"channel": trigger, "setting": setting}),
        );
    }
    // The song's pattern is the newest one.
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"].as_array().unwrap().last().unwrap()["id"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": trigger,
               "notes": [{"start": 192, "length": 192, "key": SILENT_KEY}]}),
    );
    let switched = render(&mut client, &sandbox, "switched.wav");
    let level = |samples: &[i16]| difference(samples, &vec![0; samples.len()]);
    let first = HALF_BAR - MARGIN;
    assert!(difference(&dry[..first], &switched[..first]) < 1.0);
    let second = HALF_BAR + MARGIN..HALF_BAR * 2 - MARGIN;
    assert!(level(&dry[second.clone()]) > 100.0, "the song plays on");
    assert!(
        level(&switched[second]) < 1.0,
        "the note plays the silent pattern"
    );
}

#[test]
fn descant_presets_and_voices_change_the_render() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let dry = render(&mut client, &sandbox, "dry.wav");
    let slot = add_effect(&mut client, "openstudio.descant");
    let owner = json!({"owner": "effect", "slot": slot});
    let mut last = dry;
    for preset in ["Thirds Above", "Octave Stack", "Choir 4"] {
        client.call(
            "load_preset",
            json!({"owner": owner, "preset": {"kind": "factory", "id": format!("Effects/Descant/{preset}")}}),
        );
        let wet = render(&mut client, &sandbox, "wet.wav");
        let changed = difference(&last, &wet);
        assert!(changed > 20.0, "{preset}: mean change {changed}");
        last = wet;
    }
    let params = client.call("get_processor_params", json!({"owner": owner}));
    for name in ["Voice 1 On", "Voice 2 On", "Voice 3 On", "Voice 4 On"] {
        let id = param_id(&params, name).unwrap();
        set_param(&mut client, slot, u32::try_from(id).unwrap(), 0.0);
    }
    let alone = render(&mut client, &sandbox, "alone.wav");
    assert!(difference(&last, &alone) > 20.0, "the voices stayed on");
}

#[test]
fn descant_sings_the_notes_a_muted_channel_sends_it() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    song(&mut client);
    let slot = add_effect(&mut client, "openstudio.descant");
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let source = param_id(&params, "Source").unwrap();
    set_param(&mut client, slot, u32::try_from(source).unwrap(), 1.0);
    let keys = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth", "mixer_track": 2}),
    )["channel"]
        .as_u64()
        .unwrap();
    for setting in [
        json!({"setting": "note_target", "value": TRACK}),
        json!({"setting": "muted", "value": true}),
    ] {
        client.call("set_channel", json!({"channel": keys, "setting": setting}));
    }
    // The song's pattern is the newest one.
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"].as_array().unwrap().last().unwrap()["id"].clone();
    let before = render(&mut client, &sandbox, "before.wav");
    client.call(
        "write_notes",
        json!({
            "pattern": pattern,
            "channel": keys,
            "notes": [{"start": 0, "length": 384, "key": 76}],
        }),
    );
    let after = render(&mut client, &sandbox, "after.wav");
    let changed = difference(&before, &after);
    assert!(changed > 20.0, "mean change {changed}");
}
