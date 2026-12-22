#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! The sampling tools without the app; `live.rs` runs the same loop against
//! a fake one.

mod common;

use common::chop::{check_chop_loop, check_voice_to_midi, write_voice};
use common::{Client, Sandbox};
use serde_json::json;

#[test]
fn a_voice_is_chopped_resampled_and_chopped_again() {
    let sandbox = Sandbox::new();
    let voice = sandbox.lib().join("Voice.wav");
    write_voice(&voice);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let file = check_chop_loop(&mut client, &voice);
    // Unsaved, so the audio went to the server's library folder.
    assert!(file.starts_with(sandbox.path("cache")), "{file:?}");
    let left: Vec<f32> = hound::WavReader::open(&file)
        .unwrap()
        .samples::<f32>()
        .step_by(2)
        .map(Result::unwrap)
        .collect();
    assert_eq!(left.len(), 96_000);
    let rms = (left.iter().map(|v| v * v).sum::<f32>() / left.len() as f32).sqrt();
    assert!(rms > 0.02, "{rms}");
}

#[test]
fn files_go_where_the_other_tools_can_read_them() {
    let sandbox = Sandbox::new();
    let voice = sandbox.lib().join("Voice.wav");
    write_voice(&voice);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let project = sandbox.path("Song.osp");
    client.call("save_project", json!({"path": project}));
    let source = json!({"from": "file", "path": voice});
    let chopped = client.call("chop_audio", json!({"source": source, "keys": "pitch"}));
    assert_eq!(chopped["slices"][0]["key"], 48, "{chopped}");
    let pattern = client.call(
        "chop_pattern",
        json!({"channel": chopped["channel"], "order": {"mode": "random", "seed": 4}}),
    )["pattern"]
        .clone();
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );

    let from = json!({"from": "channel", "channel": chopped["channel"]});
    let file = client.call("resample", json!({"source": from, "mode": "file"}));
    assert!(file.get("clip").is_none(), "{file}");
    let tones = client.call(
        "edit_audio_file",
        json!({"source": file["path"], "ops": [{"op": "isolate", "part": "harmonic"}]}),
    );
    assert_eq!(tones["silent"], false, "{tones}");
    client.call(
        "analyze_audio",
        json!({"source": {"from": "file", "path": tones["path"]}}),
    );
    let placed = client.call("resample", json!({"source": from, "name": "Take"}));
    let path = std::path::PathBuf::from(placed["path"].as_str().unwrap());
    assert!(path.ends_with("Rendered/Take 1.wav"), "{placed}");

    // Paths follow the same rules as everywhere else.
    let outside = sandbox.path("Outside.wav");
    write_voice(&outside);
    for tool in ["analyze_audio", "chop_audio"] {
        let refused = client.try_call(tool, json!({"source": {"from": "file", "path": outside}}));
        assert!(refused.unwrap_err().contains("outside the library folders"));
    }
    let refused = client.try_call(
        "audio_to_midi",
        json!({"source": {"from": "file", "path": outside}, "mode": "drums"}),
    );
    assert!(refused.unwrap_err().contains("outside the library folders"));
    let refused = client.try_call("resample", json!({"source": from, "dir": "Bounces"}));
    assert!(refused.unwrap_err().contains("absolute"));
    let refused = client.try_call("chop_pattern", json!({"channel": 99}));
    assert!(refused.unwrap_err().contains("99"));
}

#[test]
fn audio_becomes_notes() {
    let sandbox = Sandbox::new();
    let voice = sandbox.lib().join("Voice.wav");
    write_voice(&voice);
    let clicks = sandbox.write_clicks("Clicks.wav", 2.0, 0.5);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    check_voice_to_midi(&mut client, &voice);
    // Clicks every half second land on the beats of a kit.
    let drums = client.call(
        "audio_to_midi",
        json!({"source": {"from": "file", "path": clicks}, "mode": "drums"}),
    );
    let hits: u64 = drums["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["notes"].as_u64().unwrap())
        .sum();
    assert_eq!(hits, 4, "{drums}");
    let chords = client.call(
        "audio_to_midi",
        json!({"source": {"from": "file", "path": voice}, "mode": "chords", "voices": 1}),
    );
    assert_eq!(chords["parts"][0]["notes"], 4, "{chords}");
    let refused = client.try_call(
        "audio_to_midi",
        json!({"source": {"from": "file", "path": voice}, "mode": "chords", "voices": 9}),
    );
    assert!(refused.unwrap_err().contains("voices 9"));
}
