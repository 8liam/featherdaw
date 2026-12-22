#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Wavetable through the generic instrument tools: its presets list and
//! load, its parameters read and set by name and label, and a song on it
//! renders, in headless mode and against a fake live app.

mod common;

use std::path::Path;

use common::{Client, Sandbox};
use serde_json::{Value, json};

const WAVETABLE: &str = "openstudio.wavetable";
/// Fewest factory presets Wavetable ships.
const PRESETS: usize = 18;

fn param<'a>(params: &'a Value, name: &str) -> &'a Value {
    params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == name)
        .unwrap_or_else(|| panic!("{name} in {params}"))
}

/// Lists the presets, adds a channel from one, checks and sets parameters,
/// writes a chord and places it. Returns the channel's owner.
fn wavetable_song(client: &mut Client) -> Value {
    let listed = client.call(
        "list_presets",
        json!({"processor": WAVETABLE, "limit": 100}),
    );
    let presets = listed["presets"].as_array().unwrap();
    assert!(presets.len() >= PRESETS, "{listed}");
    assert!(
        presets
            .iter()
            .all(|preset| preset["processor"] == WAVETABLE),
        "{listed}"
    );
    let ranked = client.call(
        "list_presets",
        json!({"role": "pad", "genre": "ambient", "processor": WAVETABLE}),
    );
    assert!(
        !ranked["presets"].as_array().unwrap().is_empty(),
        "{ranked}"
    );

    let added = client.call(
        "add_instrument_channel",
        json!({"processor": WAVETABLE, "preset": "Instruments/Wavetable/Neon Supersaw"}),
    );
    let channel = added["channel"].as_u64().unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    assert_eq!(
        param(&params, "Osc 1 Table")["display"],
        "Saw to Square",
        "{params}"
    );
    assert_eq!(param(&params, "Osc 1 Unison")["value"], 7.0, "{params}");
    for name in [
        "Osc 2 Position",
        "Filter Drive",
        "LFO 2 Sync",
        "Mod 8 Amount",
        "Glide",
        "Osc 1 Warp Mode",
        "Filter 2 Cutoff",
        "Env 3 Decay",
    ] {
        param(&params, name);
    }
    let mode = param(&params, "Filter Mode")["id"].clone();
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": mode, "value": "band pass"}),
    );
    assert_eq!(set["state"]["param"]["value"], 2.0, "{set}");
    let dest = param(&params, "Mod 1 Destination")["id"].clone();
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": dest, "value": "osc 2 position"}),
    );
    assert_eq!(set["state"]["param"]["display"], "Osc 2 Position", "{set}");
    let position = param(&params, "Osc 1 Position")["id"].clone();
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": position, "value": 0.5}),
    );
    assert_eq!(set["state"]["param"]["value"], 0.5, "{set}");

    let other = client.call(
        "load_preset",
        json!({"owner": owner, "preset": "Instruments/Wavetable/Choir Drift Pad"}),
    );
    assert_ne!(other["state"]["params"], params["params"], "{other}");

    let pattern = client.call(
        "create_pattern",
        json!({"name": "Chord", "length_steps": 16}),
    )["pattern"]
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
    owner
}

/// Imports `file` into oscillator 2 of the channel behind `owner` and checks
/// it reads back and plays.
fn import_into_osc_2(client: &mut Client, owner: &Value, file: &Path) {
    let channel = &owner["channel"];
    client.call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "prism_wavetable",
               "value": {"oscillator": "b", "file": file}}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let source = &snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| &item["id"] == channel)
        .unwrap()["source"];
    assert_eq!(source["layers"], json!([null, "Import.wav"]), "{source}");
    let params = client.call("get_processor_params", json!({"owner": owner}));
    assert_eq!(param(&params, "Osc 2 Imported")["value"], 1.0, "{params}");
    assert_eq!(param(&params, "Osc 1 Imported")["value"], 0.0, "{params}");
}

fn render_left(sandbox: &Sandbox, client: &mut Client, name: &str) -> Vec<f32> {
    let wav = sandbox.path(name);
    let rendered = client.call("render_wav", json!({"path": wav}));
    assert_eq!(rendered["silent"], false, "{rendered}");
    let mut reader = hound::WavReader::open(&wav).unwrap();
    let channels = usize::from(reader.spec().channels);
    let samples: Vec<f32> = reader
        .samples::<i16>()
        .map(|sample| f32::from(sample.unwrap()) / f32::from(i16::MAX))
        .collect();
    samples.chunks(channels).map(|frame| frame[0]).collect()
}

#[test]
fn wavetable_presets_params_and_render_work_headless() {
    let sandbox = Sandbox::new();
    let file = sandbox.write_tone("Import.wav", 440.0, 0.2, 1.0);
    sandbox.write_library_config();
    let mut client = Client::spawn(&sandbox);
    let owner = wavetable_song(&mut client);
    import_into_osc_2(&mut client, &owner, &file);
    let left = render_left(&sandbox, &mut client, "wavetable.wav");
    assert!(left.iter().all(|sample| sample.is_finite()));
    assert!(left.iter().any(|sample| sample.abs() > 0.02));
    assert!(left.iter().all(|sample| sample.abs() < 1.0));
}

#[cfg(unix)]
mod live {
    //! A minimal fake app: it answers the handshake and status, and hands
    //! every other request to an in-process `Session`, as the app does.

    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;

    use serde_json::json;
    use studio_control::protocol_config::{PROTOCOL_VERSION, SOCKET_FILE_NAME};
    use studio_control::{
        Library, RequestPayload, Response, ResponseEnvelope, Session, SessionStatus,
        decode_request, encode_line,
    };
    use studio_plugin::Registry;

    use super::common::{Client, Sandbox};

    type Seen = Arc<Mutex<Vec<String>>>;

    fn label(payload: &RequestPayload) -> String {
        let op = |value: serde_json::Value| value["op"].as_str().unwrap_or("").to_owned();
        match payload {
            RequestPayload::Command(command) => {
                format!("command:{}", op(serde_json::to_value(command).unwrap()))
            }
            RequestPayload::Live(live) => {
                format!("live:{}", op(serde_json::to_value(live).unwrap()))
            }
            RequestPayload::Session(_) => "session".into(),
            _ => "other".into(),
        }
    }

    fn fake_app(listener: UnixListener, socket: std::path::PathBuf, seen: Seen) -> JoinHandle<()> {
        std::thread::spawn(move || {
            let mut session = Session::new(Arc::new(Registry::with_builtins()))
                .with_library(Library::default())
                .with_templates_dir(socket.with_file_name("templates"));
            let (stream, _) = listener.accept().unwrap();
            let mut writer = stream.try_clone().unwrap();
            for line in BufReader::new(stream).lines() {
                let Ok(line) = line else { break };
                let request = decode_request(&line).unwrap();
                let label = label(&request.payload);
                seen.lock().unwrap().push(label.clone());
                let result = match request.payload {
                    RequestPayload::Hello { protocol_version } => {
                        assert_eq!(protocol_version, PROTOCOL_VERSION);
                        Ok(Response::Hello {
                            protocol_version: PROTOCOL_VERSION,
                            live: true,
                        })
                    }
                    RequestPayload::Live(_) => Ok(Response::Done),
                    RequestPayload::Status => {
                        session
                            .handle(RequestPayload::Status)
                            .map(|response| match response {
                                Response::Status(status) => Response::Status(SessionStatus {
                                    live: true,
                                    ..status
                                }),
                                other => other,
                            })
                    }
                    payload => session.handle(payload),
                };
                let envelope = ResponseEnvelope::new(request.id, result);
                writer
                    .write_all(encode_line(&envelope).unwrap().as_bytes())
                    .unwrap();
                if label == "live:stop" {
                    break;
                }
            }
            drop(listener);
            let _ = std::fs::remove_file(socket);
        })
    }

    #[test]
    fn wavetable_presets_params_and_render_reach_the_app() {
        let sandbox = Sandbox::new();
        let file = sandbox.write_tone("Import.wav", 440.0, 0.2, 1.0);
        sandbox.write_library_config();
        let socket = sandbox.config().join(SOCKET_FILE_NAME);
        let listener = UnixListener::bind(&socket).unwrap();
        let seen: Seen = Arc::default();
        let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

        let mut client = Client::spawn(&sandbox);
        assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
        let owner = super::wavetable_song(&mut client);
        super::import_into_osc_2(&mut client, &owner, &file);
        client.call("save_project", json!({"path": sandbox.path("live.osp")}));
        let wav = sandbox.path("live.wav");
        let rendered = client.call("render_wav", json!({"path": wav}));
        assert_eq!(rendered["silent"], false, "{rendered}");
        let peak = rendered["peak"].as_f64().unwrap();
        assert!(peak > 0.0 && peak < 1.0, "{rendered}");
        client.call("stop", json!({}));
        app.join().unwrap();

        let log = seen.lock().unwrap().clone();
        for expected in [
            "command:add_instrument_channel",
            "command:set_processor_param",
            "command:load_preset",
            "command:write_notes",
            "session",
        ] {
            assert!(
                log.iter().any(|seen| seen == expected),
                "{expected} not in {log:?}"
            );
        }
    }
}
