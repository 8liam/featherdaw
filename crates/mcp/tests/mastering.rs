#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Spawns the binary, renders a decaying tone through a mixer insert, then
//! renders it again through each mastering effect and checks what changed.

mod common;

use common::{Client, Sandbox};
use serde_json::{Value, json};

/// Mixer insert the tone plays through.
const TRACK: u64 = 1;
/// One pcm16 step in dB near the ceilings checked here, as slack.
const LSB_DB: f64 = 0.01;

/// What one render measured.
struct Level {
    peak_dbfs: f64,
    rms_dbfs: f64,
}

impl Level {
    fn crest_db(&self) -> f64 {
        self.peak_dbfs - self.rms_dbfs
    }
}

fn render(client: &mut Client, sandbox: &Sandbox, name: &str) -> Level {
    let rendered = client.call("render_wav", json!({"path": sandbox.path(name)}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    let measured = &rendered["measured"];
    Level {
        peak_dbfs: measured["peak_dbfs"].as_f64().unwrap(),
        rms_dbfs: measured["rms_dbfs"].as_f64().unwrap(),
    }
}

/// Finds the parameter id called `name` anywhere in a params reply.
fn param_id(params: &Value, name: &str) -> Option<u64> {
    match params {
        Value::Object(map) => {
            if map.get("name").and_then(Value::as_str) == Some(name)
                && let Some(id) = map.get("id").and_then(Value::as_u64)
            {
                return Some(id);
            }
            map.values().find_map(|value| param_id(value, name))
        }
        Value::Array(items) => items.iter().find_map(|value| param_id(value, name)),
        _ => None,
    }
}

/// Adds `processor` to the insert, sets `values` by name, renders, removes
/// the effect again and returns the level.
fn through(
    client: &mut Client,
    sandbox: &Sandbox,
    processor: &str,
    values: &[(&str, f64)],
) -> Level {
    let slot = client.call(
        "add_effect",
        json!({"track": TRACK, "processor": processor}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    for (name, value) in values {
        let id = param_id(&params, name).unwrap_or_else(|| panic!("{processor} has no {name}"));
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
    }
    let level = render(client, sandbox, &format!("{processor}.wav"));
    client.call("remove_effect", json!({"slot": slot}));
    level
}

#[test]
fn mastering_effects_change_a_render_as_promised() {
    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Hit.wav", 180.0, 2.0, 12.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);

    let processors = client.call("list_processors", json!({"kind": "effect"}));
    for id in [
        "openstudio.multiband",
        "openstudio.maximizer",
        "openstudio.soft_clipper",
        "openstudio.transient",
        "openstudio.trisquash",
    ] {
        assert!(processors.to_string().contains(id), "{id} not listed");
    }

    let channel = client.call(
        "add_sampler_channel",
        json!({"sample": tone, "mixer_track": TRACK}),
    )["channel"]
        .as_u64()
        .unwrap();
    let pattern = client.call("create_pattern", json!({"name": "Hit"}))["pattern"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel,
               "notes": [{"start": 0, "length": 384, "key": 60}]}),
    );
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    );
    let dry = render(&mut client, &sandbox, "dry.wav");
    assert!(dry.peak_dbfs > -12.0, "dry peak {}", dry.peak_dbfs);

    let multiband = through(
        &mut client,
        &sandbox,
        "openstudio.multiband",
        &[("Input", 18.0), ("Ceiling", -6.0)],
    );
    assert!(
        multiband.peak_dbfs <= -6.0 + LSB_DB,
        "{}",
        multiband.peak_dbfs
    );
    assert!(
        multiband.rms_dbfs > dry.rms_dbfs + 3.0,
        "{}",
        multiband.rms_dbfs
    );

    // Hold the tone in band 2 and pull its tail up toward the attack.
    let lifted = through(
        &mut client,
        &sandbox,
        "openstudio.multiband",
        &[
            ("Crossover 1", 60.0),
            ("Band 2 Threshold", 0.0),
            ("Band 2 Up Threshold", -12.0),
            ("Band 2 Upward", 0.9),
            ("Band 2 Attack", 1.0),
            ("Band 2 Release", 20.0),
        ],
    );
    assert!(
        lifted.rms_dbfs > dry.rms_dbfs + 2.0,
        "rms {} vs {}",
        lifted.rms_dbfs,
        dry.rms_dbfs
    );
    // Soloing the band an octave above the tone leaves only its skirt.
    let soloed = through(
        &mut client,
        &sandbox,
        "openstudio.multiband",
        &[
            ("Crossover 1", 60.0),
            ("Crossover 2", 360.0),
            ("Band 3 Solo", 1.0),
        ],
    );
    assert!(
        soloed.rms_dbfs < dry.rms_dbfs - 15.0,
        "rms {} vs {}",
        soloed.rms_dbfs,
        dry.rms_dbfs
    );
    // Mix at zero is the dry sum, so only Output shows.
    let blended = through(
        &mut client,
        &sandbox,
        "openstudio.multiband",
        &[
            ("Band 2 Threshold", -40.0),
            ("Band 2 Ratio", 20.0),
            ("Mix", 0.0),
            ("Output", -6.0),
        ],
    );
    assert!(
        (blended.rms_dbfs - dry.rms_dbfs + 6.0).abs() < 0.2,
        "rms {} vs {}",
        blended.rms_dbfs,
        dry.rms_dbfs
    );

    let maximized = through(
        &mut client,
        &sandbox,
        "openstudio.maximizer",
        &[("Amount", 1.0), ("Ceiling", -3.0)],
    );
    assert!(
        maximized.peak_dbfs <= -3.0 + LSB_DB,
        "{}",
        maximized.peak_dbfs
    );
    assert!(
        maximized.rms_dbfs > dry.rms_dbfs + 3.0,
        "{}",
        maximized.rms_dbfs
    );

    let clipped = through(
        &mut client,
        &sandbox,
        "openstudio.soft_clipper",
        &[("Threshold", -20.0), ("Oversampling", 2.0)],
    );
    assert!(clipped.peak_dbfs <= -20.0 + LSB_DB, "{}", clipped.peak_dbfs);
    assert!(
        clipped.crest_db() < dry.crest_db() - 3.0,
        "{}",
        clipped.crest_db()
    );

    let squashed = through(
        &mut client,
        &sandbox,
        "openstudio.trisquash",
        &[
            ("Depth", 1.0),
            ("Time", 0.0),
            ("Mid Down Threshold", 0.0),
            ("Mid Up Threshold", -12.0),
            ("Mid Up Ratio", 8.0),
        ],
    );
    // The decaying tail is lifted toward the attack.
    assert!(
        squashed.rms_dbfs > dry.rms_dbfs + 2.0,
        "rms {} vs {}",
        squashed.rms_dbfs,
        dry.rms_dbfs
    );
    assert!(
        squashed.crest_db() < dry.crest_db() - 1.0,
        "crest {} vs {}",
        squashed.crest_db(),
        dry.crest_db()
    );

    let shaped = through(
        &mut client,
        &sandbox,
        "openstudio.transient",
        &[("Attack", 12.0), ("Sustain", -12.0)],
    );
    assert!(
        shaped.crest_db() > dry.crest_db() + 2.0,
        "crest {} vs {}",
        shaped.crest_db(),
        dry.crest_db()
    );
}
