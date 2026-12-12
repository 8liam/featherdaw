#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Spawns the binary and runs the reference song tools headlessly: analyze
//! a synthesized reference, plan, build into the open project and compare.

mod common;

use common::{Client, REFERENCE_BPM, Sandbox};
use serde_json::json;

const TOOLS: [&str; 4] = [
    "analyze_reference",
    "plan_from_reference",
    "build_from_reference",
    "compare_to_reference",
];

#[test]
fn analyzes_plans_builds_and_compares_a_reference() {
    let sandbox = Sandbox::new();
    // Outside the library folders on purpose: references only need to exist.
    let reference = sandbox.path("reference.wav");
    common::write_reference_song(&reference);
    sandbox.write_library_config();

    let mut client = Client::spawn(&sandbox);
    let names = client.tool_names();
    for name in TOOLS {
        assert!(names.iter().any(|n| n == name), "missing {name}");
    }

    let analyzed = client.call("analyze_reference", json!({"path": reference}));
    let profile = &analyzed["profile"];
    let bpm = profile["tempo"]["value"].as_f64().unwrap();
    assert!((bpm - REFERENCE_BPM).abs() <= 1.0, "{bpm}");
    // The analyzer starts this pad-only intro's grid a few bars late, so it
    // can read the relative C major (I-V-vi-IV); the chords are the same.
    let key = &profile["key"]["value"];
    assert!(
        *key == json!({"root": "A", "scale": "minor"})
            || *key == json!({"root": "C", "scale": "major"}),
        "{key}"
    );
    let mut names: Vec<String> = profile["progression"]["value"]["names"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap().to_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["Am", "C", "F", "G"]);
    let pinned = client.call(
        "analyze_reference",
        json!({"path": reference, "overrides": {"key": {"root": "A", "scale": "minor"}}}),
    );
    assert_eq!(
        pinned["profile"]["progression"]["value"]["numerals"], "i-VI-III-VII",
        "numerals follow the key override"
    );
    let overridden = client.call(
        "analyze_reference",
        json!({"path": reference, "overrides": {"bpm": 120.0, "progression": "i-iv-v-i"}}),
    );
    assert_eq!(overridden["profile"]["tempo"]["value"], 120.0);
    assert_eq!(overridden["profile"]["tempo"]["source"], "override");
    assert_eq!(
        overridden["profile"]["progression"]["value"]["numerals"],
        "i-iv-v-i"
    );

    let relative = client.try_call("analyze_reference", json!({"path": "reference.wav"}));
    assert!(relative.unwrap_err().contains("absolute"));
    let text = sandbox.path("notes.txt");
    std::fs::write(&text, "not audio").unwrap();
    let not_audio = client.try_call("analyze_reference", json!({"path": text}));
    assert!(not_audio.unwrap_err().contains("audio file"));

    let options = json!({"bars": 12, "seed": 7});
    let planned = client.call(
        "plan_from_reference",
        json!({"path": reference, "options": options}),
    );
    let stages = planned["plan"]["stages"].as_array().unwrap().len();
    assert!(stages >= 5, "{planned}");
    assert_eq!(
        client.call("connection_status", json!({}))["undo_steps"],
        0,
        "planning changes nothing"
    );
    let reference_text = reference.to_string_lossy().to_string();
    assert!(
        !planned["plan"].to_string().contains(&reference_text),
        "the reference is never placed in the project"
    );

    let built = client.call(
        "build_from_reference",
        json!({"path": reference, "options": options}),
    );
    assert_eq!(built["applied"]["stages"].as_array().unwrap().len(), stages);
    assert_eq!(
        client.call("connection_status", json!({}))["undo_steps"],
        stages,
        "one undo step per stage"
    );

    let snapshot = client.call("project_snapshot", json!({}));
    assert!(
        snapshot["channels"]
            .as_array()
            .unwrap()
            .iter()
            .any(|channel| channel["name"] == "Lead"),
        "a default build carries a new melody: {}",
        snapshot["channels"]
    );

    let compared = client.call("compare_to_reference", json!({"path": reference}));
    let score = compared["score"].as_f64().unwrap();
    assert!((0.0..=100.0).contains(&score), "{compared}");
    assert_eq!(compared["dimensions"].as_array().unwrap().len(), 8);
    assert!(
        compared["diffs"]["tempo_bpm"].as_f64().unwrap().abs() <= 1.0,
        "{}",
        compared["summary"]
    );
    println!("{}", compared["summary"]);

    let itself = client.call(
        "compare_to_reference",
        json!({"path": reference, "rendered_path": reference}),
    );
    assert!(
        itself["score"].as_f64().unwrap() >= 95.0,
        "{}",
        itself["summary"]
    );
}
