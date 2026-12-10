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
