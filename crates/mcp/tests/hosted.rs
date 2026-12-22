#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Hosted plugins in headless mode, with the Audio Units every Mac ships:
//! Apple's DLSMusicDevice instrument and AUDelay effect.

mod common;

use common::{Client, Sandbox};
use serde_json::{Value, json};

const BAR_TICKS: u64 = 384;
const DLS_NAME: &str = "DLSMusicDevice";
const DELAY_ID: &str = "au:aufx:dely:appl";
/// AUDelay's wet/dry mix parameter, in percent.
const DELAY_WET_DRY: u32 = 0;

fn processor_id(list: &Value, name: &str) -> String {
    list["processors"]
        .as_array()
        .unwrap()
        .iter()
        .find(|processor| processor["name"] == name)
        .and_then(|processor| processor["id"].as_str())
        .unwrap_or_else(|| panic!("{name} not listed: {list}"))
        .to_owned()
}

fn render(client: &mut Client, sandbox: &Sandbox, name: &str) -> Value {
    let wav = sandbox.path(name);
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert!(wav.is_file());
    rendered
}

#[test]
fn apple_audio_units_play_in_headless_renders() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);

    let instruments = client.call("list_processors", json!({"kind": "instrument"}));
    let dls = processor_id(&instruments, DLS_NAME);
    assert!(dls.starts_with("au:aumu:"), "{dls}");
    let effects = client.call("list_processors", json!({"kind": "effect"}));
    assert_eq!(processor_id(&effects, "AUDelay"), DELAY_ID);
    let wrong_kind = client.try_call("add_effect", json!({"track": 0, "processor": dls}));
    assert!(wrong_kind.is_err());

    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": dls, "name": "GM"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let pattern = client.call("create_pattern", json!({"name": "Chord"}))["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "notes": [
            {"start": 0, "length": 192, "key": 60},
            {"start": 0, "length": 192, "key": 64},
            {"start": 0, "length": 192, "key": 67}
        ]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let info = client.call("project_info", json!({}));
    assert_eq!(info["song_length"], BAR_TICKS);

    let dry = render(&mut client, &sandbox, "dry.wav");
    assert_eq!(dry["silent"], false, "{dry}");

    let slot = client.call("add_effect", json!({"track": 0, "processor": DELAY_ID}))["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let wet_dry = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["id"] == DELAY_WET_DRY)
        .unwrap_or_else(|| panic!("no wet/dry parameter: {params}"))
        .clone();
    let max = wet_dry["max"].as_f64().unwrap();
    client.call(
        "set_processor_param",
        json!({"owner": owner, "param": DELAY_WET_DRY, "value": max}),
    );
    let read = client.call("get_processor_params", json!({"owner": owner}));
    let value = read["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["id"] == DELAY_WET_DRY)
        .and_then(|param| param["value"].as_f64());
    assert_eq!(value, Some(max), "{read}");

    let wet = render(&mut client, &sandbox, "wet.wav");
    assert_eq!(wet["silent"], false, "{wet}");
    assert_ne!(dry["peak"], wet["peak"], "the delay changed nothing");

    let project = sandbox.path("hosted.osp");
    client.call("save_project", json!({"path": project}));
    client.call("open_project", json!({"path": project}));
    let snapshot = client.call("project_snapshot", json!({}));
    let text = snapshot.to_string();
    assert!(text.contains(&dls), "{snapshot}");
    assert!(text.contains(DELAY_ID), "{snapshot}");
    let reopened = render(&mut client, &sandbox, "reopened.wav");
    assert_eq!(reopened["peak"], wet["peak"], "{reopened}");
}

#[test]
fn a_sandboxed_audio_unit_plays_in_headless_renders() {
    if !cfg!(target_os = "macos") {
        return;
    }
    let sandbox = Sandbox::new();
    let mut client = Client::spawn(&sandbox);
    let instruments = client.call("list_processors", json!({"kind": "instrument"}));
    let dls = processor_id(&instruments, DLS_NAME);
    let channel = client.call("add_instrument_channel", json!({"processor": dls}))["channel"]
        .as_u64()
        .unwrap();
    let pattern = client.call("create_pattern", json!({"name": "Hit"}))["pattern"].clone();
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel, "mode": "replace_lane",
               "notes": [{"start": 0, "length": BAR_TICKS / 2, "key": 60}]}),
    );
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let plain = render(&mut client, &sandbox, "plain.wav");
    let owner = json!({"owner": "channel", "channel": channel});
    let set = client.call(
        "set_plugin_sandbox",
        json!({"owner": owner, "sandbox": true}),
    );
    assert!(set.to_string().contains("\"sandbox\":true"), "{set}");
    let sandboxed = render(&mut client, &sandbox, "sandboxed.wav");
    let peak = |report: &Value| {
        report["loudness"]["true_peak_dbtp"]
            .as_f64()
            .unwrap_or_else(|| panic!("no peak: {report}"))
    };
    assert!(
        (peak(&plain) - peak(&sandboxed)).abs() < 0.5,
        "{plain} {sandboxed}"
    );
    let live_only = client.try_call("reload_plugin", json!({"owner": owner}));
    assert!(live_only.is_err());
}
