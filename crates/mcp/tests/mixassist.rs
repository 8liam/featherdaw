#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Spawns the binary and builds, renders and mixes a two-track set headlessly
//! with the mix assistant and set builder tools.

mod common;

use std::path::Path;

use common::{Client, Sandbox};
use serde_json::json;

const TOOLS: [&str; 5] = [
    "mix_analyze",
    "mix_apply_suggestions",
    "set_plan",
    "set_build",
    "set_render",
];

/// Largest absolute sample of a WAV file, as a fraction of full scale.
fn wav_peak(path: &Path) -> f32 {
    let mut reader = hound::WavReader::open(path).unwrap();
    let spec = reader.spec();
    match spec.sample_format {
        hound::SampleFormat::Float => reader
            .samples::<f32>()
            .map(|sample| sample.unwrap().abs())
            .fold(0.0, f32::max),
        hound::SampleFormat::Int => {
            let full = (1_i64 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|sample| sample.unwrap().unsigned_abs() as f32 / full)
                .fold(0.0, f32::max)
        }
    }
}

#[test]
fn plans_builds_renders_and_mixes_a_set() {
    let sandbox = Sandbox::new();
    let first = sandbox.write_tone("Track A.wav", 220.0, 4.0, 0.0);
    let second = sandbox.write_tone("Track B.wav", 330.0, 4.0, 0.0);
    let outside = sandbox.path("outside.wav");
    common::write_tone(&outside, 440.0, 1.0, 0.0);
    sandbox.write_library_config();

    let mut client = Client::spawn(&sandbox);
    let names = client.tool_names();
    for name in TOOLS {
        assert!(names.iter().any(|n| n == name), "missing {name}");
    }
    assert_eq!(
        client.call("connection_status", json!({}))["mode"],
        "headless"
    );

    let request = json!({"tracks": [{"path": first}, {"path": second}],
                         "order": "as_given", "overlap_bars": 1.0});
    let planned = client.call("set_plan", request.clone());
    assert_eq!(planned["tracks"].as_array().unwrap().len(), 2, "{planned}");
    assert!(planned["summary"].as_str().unwrap().len() > 10);
    let stages = planned["plan"]["stages"].as_array().unwrap().len();
    assert!(stages >= 1, "{planned}");
    // Planning changes nothing.
    assert_eq!(client.call("connection_status", json!({}))["undo_steps"], 0);

    let rejected = client.try_call("set_plan", json!({"tracks": [{"path": outside}]}));
    assert!(rejected.unwrap_err().contains("outside the library"));

    let built = client.call("set_build", request);
    assert_eq!(
        built["applied"]["stages"].as_array().unwrap().len(),
        stages,
        "{built}"
    );
    let status = client.call("connection_status", json!({}));
    assert_eq!(status["undo_steps"], stages, "one undo step per stage");

    let wav = sandbox.path("set.wav");
    let rendered = client.call("set_render", json!({"path": wav}));
    assert_eq!(rendered["clipping"], false, "{rendered}");
    assert!(rendered["seconds"].as_f64().unwrap() > 4.0, "{rendered}");
    assert!(wav_peak(&wav) > 0.01, "silent render: {rendered}");
    let bad = client.try_call("set_render", json!({"path": "relative.wav"}));
    assert!(bad.unwrap_err().contains("absolute"));

    let analyzed = client.call("mix_analyze", json!({}));
    assert!(analyzed["summary"].is_string(), "{analyzed}");
    let steps_before = client.call("connection_status", json!({}))["undo_steps"].clone();
    let applied = client.call("mix_apply_suggestions", json!({"plan": analyzed["plan"]}));
    let mix_stages = analyzed["plan"]["stages"].as_array().unwrap().len();
    assert_eq!(applied["stages"].as_array().unwrap().len(), mix_stages);
    let steps_after = client.call("connection_status", json!({}))["undo_steps"].clone();
    assert_eq!(
        steps_after.as_u64().unwrap(),
        steps_before.as_u64().unwrap() + mix_stages as u64
    );
}

/// Snake_case names of the underground genres.
const NEW_GENRES: [&str; 6] = ["jerk", "plugg", "pluggnb", "rage", "jersey_club", "uk_jerk"];
/// Sixteenth steps in a 4/4 bar.
const STEPS_PER_BAR: usize = 16;

/// Average steps with a hit per bar, across every lane of a `drum_groove`.
fn hits_per_bar(groove: &serde_json::Value) -> f64 {
    let lanes = groove["lanes"].as_array().unwrap();
    let steps = lanes[0]["velocities"].as_array().unwrap().len();
    let hits = lanes
        .iter()
        .flat_map(|lane| lane["velocities"].as_array().unwrap())
        .filter(|velocity| velocity.as_f64().unwrap() > 0.0)
        .count();
    hits as f64 / (steps / STEPS_PER_BAR) as f64
}

#[test]
fn underground_genres_reach_the_compose_and_preset_tools() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    for genre in NEW_GENRES {
        let profile = client.call("genre_profile", json!({"genre": genre}));
        assert!(profile["mix"]["loudness_lufs"].is_number(), "{profile}");
        let plan = client.call("song_plan", json!({"genre": genre}));
        assert!(!plan["sections"].as_array().unwrap().is_empty(), "{plan}");
        let presets = client.call("list_presets", json!({"genre": genre}));
        assert!(presets["total"].as_u64().unwrap() > 0, "{genre}: {presets}");
    }
    let jerk = client.call("genre_profile", json!({"genre": "jerk"}));
    assert_eq!(jerk["mix"]["center_core"], true, "{jerk}");

    for variant in 0..2 {
        let groove = client.call(
            "drum_groove",
            json!({"genre": "jerk", "steps": 128, "variant": variant}),
        );
        let density = hits_per_bar(&groove);
        assert!((6.0..=10.0).contains(&density), "jerk {variant}: {density}");
    }

    let plan = client.call("song_plan", json!({"genre": "jerk"}));
    let moves: Vec<_> = plan["sections"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|section| section["moves"].as_array().cloned().unwrap_or_default())
        .map(|step| step["kind"].as_str().unwrap().to_owned())
        .collect();
    for kind in ["drum_cut", "pause", "underwater"] {
        assert!(moves.iter().any(|m| m == kind), "no {kind}: {moves:?}");
    }

    let unknown = client
        .try_call("list_presets", json!({"genre": "polka"}))
        .unwrap_err();
    assert!(unknown.contains("jersey_club"), "{unknown}");
}

#[test]
fn mix_analyze_takes_a_genre_headless() {
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let beat = common::rap_beat(&sandbox, &mut client);
    let steps = client.call("connection_status", json!({}))["undo_steps"].clone();

    let generic = client.call("mix_analyze", json!({}));
    let jerk = client.call("mix_analyze", json!({"genre": "jerk"}));
    for insert in [beat.kick, beat.bass, beat.snap] {
        assert_eq!(common::pan_after(&jerk, insert), 0.0, "insert {insert}");
    }
    assert_ne!(common::pan_after(&jerk, beat.hat), 0.0, "hats still spread");
    let loudness = |analyzed: &serde_json::Value| {
        analyzed["report"]["master_after"]["loudness_lufs"]
            .as_f64()
            .unwrap()
    };
    assert!(
        loudness(&jerk) > loudness(&generic) + 2.0,
        "jerk {} vs generic {}",
        loudness(&jerk),
        loudness(&generic)
    );
    // Planning changes nothing.
    assert_eq!(
        client.call("connection_status", json!({}))["undo_steps"],
        steps
    );

    let bad = client
        .try_call("mix_analyze", json!({"genre": "polka"}))
        .unwrap_err();
    assert!(bad.contains("polka"), "{bad}");
}
