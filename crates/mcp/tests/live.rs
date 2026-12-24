// The app serves its control socket only on Unix.
#![cfg(unix)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "test"
)]

//! Live mode against a fake app: a Unix socket server in the test that
//! answers with an in-process `Session`, the way the app's server will.

mod common;

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use common::{Client, Sandbox};
use serde_json::json;
use studio_control::config::MAX_BATCH_COMMANDS;
use studio_control::protocol_config::{PROTOCOL_VERSION, SOCKET_FILE_NAME};
use studio_control::{
    CrashedPluginView, EngineHealth, GainMeterView, GhostNotesView, LaunchAction,
    LaunchQuantizeSpec, LaunchedTrackView, LaunchesView, Library, LiveCommand, PanelSpec,
    PlayModeSpec, PluginsView, ProcessorOwner, PunchModeSpec, PunchSpec, RecordFilterView,
    RequestPayload, Response, ResponseEnvelope, Session, SessionStatus, SpectrumBandView,
    ThemeSpec, ThemeView, UiView, decode_request, encode_line,
};
use studio_core::{ChannelId, ClipId, PatternId, Tick};
use studio_plugin::Registry;

/// Requests the fake app saw, by kind.
type Seen = Arc<Mutex<Vec<String>>>;

fn kind(payload: &RequestPayload) -> String {
    match payload {
        RequestPayload::Hello { .. } => "hello".into(),
        RequestPayload::Status => "status".into(),
        RequestPayload::Command(command) => format!("command:{}", op_name(command)),
        RequestPayload::Batch { .. } => "batch".into(),
        RequestPayload::Query(_) => "query".into(),
        RequestPayload::Catalog(_) => "catalog".into(),
        RequestPayload::Library(_) => "library".into(),
        RequestPayload::Session(_) => "session".into(),
        RequestPayload::Live(live) => format!("live:{}", op_name(live)),
    }
}

fn op_name<T: serde::Serialize>(value: &T) -> String {
    serde_json::to_value(value).unwrap()["op"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// The fake app's selection, enough to answer `describe_ui`.
#[derive(Default)]
struct FakeUi {
    pattern: u32,
    channels: Vec<u32>,
    panels: Vec<PanelSpec>,
    record_filter: RecordFilterView,
    audio_file: Option<std::path::PathBuf>,
    pitch_file: Option<std::path::PathBuf>,
    theme: Option<ThemeSpec>,
    launched: Vec<LaunchedTrackView>,
    ghosts: GhostNotesView,
    plugins: PluginsView,
}

impl FakeUi {
    fn handle(&mut self, command: LiveCommand) -> Response {
        match command {
            LiveCommand::SelectPattern { pattern } | LiveCommand::EditPattern { pattern, .. } => {
                self.pattern = pattern.0;
            }
            LiveCommand::SelectChannel { channel } => self.channels = vec![channel.0],
            LiveCommand::OpenPianoRoll {
                channel, pattern, ..
            } => {
                self.pattern = pattern.map_or(self.pattern, |pattern| pattern.0);
                self.channels = vec![channel.0];
                self.show(PanelSpec::PianoRoll);
            }
            LiveCommand::ShowPanel { panel } => self.show(panel),
            LiveCommand::ReadVisualizer { slot, bands } => {
                let bands = (0..bands.unwrap_or(16))
                    .map(|index| SpectrumBandView {
                        hz: 20.0 * 2.0_f32.powi(index as i32),
                        db: -12.0,
                    })
                    .collect();
                return Response::VisualizerReadout {
                    slot,
                    sample_rate: 48_000,
                    peak_db: [-6.0, -6.5],
                    rms_db: [-9.0, -9.5],
                    bands,
                };
            }
            LiveCommand::ReadEffectMeters { slot } => {
                return Response::EffectMeters {
                    slot,
                    input_db: [-6.0, -6.5],
                    output_db: [-3.0, -3.5],
                    reduction_db: 4.0,
                    correlation: 0.9,
                    width: 0.1,
                    gains: vec![GainMeterView {
                        label: "Duck".to_owned(),
                        db: -4.0,
                    }],
                };
            }
            LiveCommand::OpenAudioEditor { path } => {
                self.audio_file = Some(path);
                self.show(PanelSpec::AudioEditor);
            }
            LiveCommand::OpenPitchEditor { path, .. } => {
                self.pitch_file = path;
                self.show(PanelSpec::PitchEditor);
            }
            LiveCommand::SetRecordFilter {
                notes,
                audio,
                automation,
                quantize,
                loop_takes,
                punch,
                punch_start,
                punch_end,
                count_in,
                count_in_bars,
                latency_offset_us,
            } => {
                let filter = &mut self.record_filter;
                filter.punch = match (punch, punch_start, punch_end) {
                    (Some(PunchModeSpec::Off), ..) => PunchSpec::Off,
                    (Some(PunchModeSpec::Selection), ..) => PunchSpec::Selection,
                    (Some(PunchModeSpec::Range), Some(start), Some(end)) => {
                        PunchSpec::Range { start, end }
                    }
                    _ => filter.punch,
                };
                filter.count_in = count_in.unwrap_or(filter.count_in);
                filter.count_in_bars = count_in_bars.unwrap_or(filter.count_in_bars);
                filter.latency_offset_us = latency_offset_us.unwrap_or(filter.latency_offset_us);
                filter.notes = notes.unwrap_or(filter.notes);
                filter.audio = audio.unwrap_or(filter.audio);
                filter.automation = automation.unwrap_or(filter.automation);
                filter.quantize = quantize.unwrap_or(filter.quantize);
                filter.loop_takes = loop_takes.unwrap_or(filter.loop_takes);
            }
            LiveCommand::DumpScoreLog { .. } => {
                return Response::ScoreLogDumped {
                    pattern: PatternId(self.pattern),
                    channel: ChannelId(self.channels.first().copied().unwrap_or(1)),
                    notes: 3,
                };
            }
            LiveCommand::Launch {
                action: LaunchAction::Press,
                track: Some(track),
                scene,
                quantize,
            } => {
                assert_eq!(quantize, Some(LaunchQuantizeSpec::Beat));
                self.launched = vec![LaunchedTrackView {
                    track,
                    scene,
                    queued: None,
                }];
            }
            LiveCommand::Launch {
                action: LaunchAction::Stop,
                ..
            } => self.launched.clear(),
            LiveCommand::Launch {
                action: LaunchAction::EndRecord,
                ..
            } => {
                return Response::ClipsPlaced {
                    clips: vec![ClipId(77)],
                };
            }
            LiveCommand::SetSandboxDefault { on } => self.plugins.sandbox_default = on,
            LiveCommand::ReloadPlugin { owner } => {
                self.plugins
                    .crashed
                    .retain(|crashed| crashed.owner != owner);
            }
            LiveCommand::SetTheme { theme } => self.theme = Some(theme),
            LiveCommand::SetGhostNotes {
                show,
                hidden_channels,
            } => {
                if let Some(show) = show {
                    self.ghosts.show = show;
                }
                if let Some(hidden) = hidden_channels {
                    self.ghosts.hidden_channels = hidden;
                }
            }
            LiveCommand::DescribeUi => {
                let theme = self.theme.unwrap_or(ThemeSpec::Dark);
                return Response::Ui(UiView {
                    current_pattern: PatternId(self.pattern),
                    current_pattern_name: None,
                    selected_channels: self.channels.iter().copied().map(ChannelId).collect(),
                    open_panels: self.panels.clone(),
                    play_mode: PlayModeSpec::Pattern,
                    playing: false,
                    playhead: Tick(0),
                    tempo_bpm: 140.0,
                    record_armed: false,
                    record_filter: self.record_filter,
                    audio_editor_file: self.audio_file.clone(),
                    pitch_editor_file: self.pitch_file.clone(),
                    engine: Some(fake_health()),
                    performance: Some(LaunchesView {
                        recording: false,
                        tracks: self.launched.clone(),
                    }),
                    theme: ThemeView {
                        choice: theme,
                        shown: match theme {
                            ThemeSpec::System => ThemeSpec::Light,
                            fixed => fixed,
                        },
                    },
                    ghost_notes: self.ghosts.clone(),
                    plugins: self.plugins.clone(),
                });
            }
            _ => {}
        }
        Response::Done
    }

    fn show(&mut self, panel: PanelSpec) {
        if !self.panels.contains(&panel) {
            self.panels.push(panel);
        }
    }
}

/// What the fake app reports about its audio engine.
fn fake_health() -> EngineHealth {
    EngineHealth {
        device: Some("Fake output".into()),
        running: true,
        sample_rate: 48_000,
        last_callback_ms: Some(3),
        master_peak_db: -12.5,
        xruns: 7,
        missing_device: Some("Interface".into()),
    }
}

/// Serves one connection. Live requests answer `done`; a `stop` request is
/// answered, then the app "quits": the connection closes and the socket goes.
fn fake_app(listener: UnixListener, socket: std::path::PathBuf, seen: Seen) -> JoinHandle<()> {
    std::thread::spawn(move || {
        // Templates stay in the sandbox, as the app's config folder would.
        let templates = socket.with_file_name("templates");
        let mut session = Session::new(Arc::new(Registry::with_builtins()))
            .with_library(Library::default())
            .with_templates_dir(templates);
        let mut ui = FakeUi {
            plugins: PluginsView {
                sandbox_default: false,
                crashed: vec![CrashedPluginView {
                    owner: ProcessorOwner::Channel {
                        channel: ChannelId(1),
                    },
                    reason: "killed by signal 11".into(),
                }],
            },
            ..FakeUi::default()
        };
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        for line in BufReader::new(stream).lines() {
            let Ok(line) = line else { break };
            let request = decode_request(&line).unwrap();
            let label = kind(&request.payload);
            seen.lock().unwrap().push(label.clone());
            let result = match request.payload {
                RequestPayload::Hello { protocol_version } => {
                    assert_eq!(protocol_version, PROTOCOL_VERSION);
                    Ok(Response::Hello {
                        protocol_version: PROTOCOL_VERSION,
                        live: true,
                    })
                }
                RequestPayload::Live(live) => Ok(ui.handle(live)),
                // The app reports its engine with the status.
                RequestPayload::Status => {
                    session
                        .handle(RequestPayload::Status)
                        .map(|response| match response {
                            Response::Status(status) => Response::Status(SessionStatus {
                                live: true,
                                engine: Some(fake_health()),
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
fn live_mode_talks_to_the_app_and_falls_back_when_it_quits() {
    let sandbox = Sandbox::new();
    let clicks = sandbox.write_clicks("Clicks.wav", 1.0, 0.25);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    let status = client.call("connection_status", json!({}));
    assert_eq!(status["mode"], "live", "{status}");
    assert_eq!(status["engine"]["device"], "Fake output", "{status}");
    assert_eq!(status["engine"]["running"], true, "{status}");
    assert_eq!(status["engine"]["master_peak_db"], -12.5, "{status}");
    assert_eq!(status["engine"]["xruns"], 7, "{status}");
    assert_eq!(status["engine"]["missing_device"], "Interface", "{status}");

    let tempo = client.call("set_tempo", json!({"bpm": 140.0}));
    assert_eq!(tempo["state"]["tempo_bpm"], 140.0, "readback: {tempo}");
    client.call("set_swing", json!({"amount": 0.25}));
    client.call("set_mpe", json!({"mode": "upper", "members": 7}));
    let info = client.call("project_info", json!({}));
    assert_eq!(info["tempo_bpm"], 140.0);
    assert_eq!(info["swing"], 0.25);
    assert_eq!(info["mpe"]["mode"], "upper");
    assert_eq!(info["mpe"]["members"], 7);
    let copy = client.call("clone_channel", json!({"channel": 1}))["channel"]
        .as_u64()
        .unwrap();
    client.call("move_channel", json!({"channel": copy, "index": 0}));
    let routed = client.call("assign_free_mixer_track", json!({"channel": copy}));
    assert_eq!(routed["track"], 1);
    assert_eq!(routed["state"]["id"], copy, "readback: {routed}");
    let first_pattern = client.call("project_snapshot", json!({}))["patterns"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "fill_steps",
        json!({"pattern": first_pattern, "channel": copy, "every": 4}),
    );
    let reversed = client.call(
        "transform_steps",
        json!({"pattern": first_pattern, "channel": copy, "transform": {"kind": "reverse"}}),
    );
    assert_eq!(
        reversed["state"]["lane"]["channel"], copy,
        "readback: {reversed}"
    );
    client.call(
        "transform_steps",
        json!({"pattern": first_pattern, "channel": copy,
               "transform": {"kind": "randomize", "seed": 3}}),
    );
    client.call(
        "set_channel",
        json!({"channel": copy, "setting": {"setting": "loop_steps", "value": 5}}),
    );
    client.call(
        "set_channel",
        json!({"channel": copy, "setting": {"setting": "group", "value": "Perc"}}),
    );
    let looped = client.call("project_snapshot", json!({}))["channels"][0].clone();
    assert_eq!(looped["loop_steps"], 5, "{looped}");
    assert_eq!(looped["group"], "Perc", "{looped}");
    client.call(
        "rename_channel_group",
        json!({"group": "Perc", "name": "Hats"}),
    );
    client.call(
        "set_channel",
        json!({"channel": copy, "setting": {"setting": "loop_beats", "value": 3}}),
    );
    client.call(
        "set_channel",
        json!({"channel": copy, "setting": {"setting": "time_shift", "value": 0.25}}),
    );
    let looped = client.call("project_snapshot", json!({}))["channels"][0].clone();
    assert_eq!(looped["loop_steps"], 12, "{looped}");
    assert_eq!(looped["voice"]["time_shift"], 0.25, "{looped}");
    assert_eq!(looped["group"], "Hats", "{looped}");
    let created = client.call("create_pattern", json!({"name": "Live"}));
    let pattern = created["pattern"].as_u64().unwrap();
    assert_eq!(created["state"]["id"], pattern, "readback: {created}");
    assert_eq!(created["state"]["name"], "Live");
    client.call("move_pattern", json!({"pattern": pattern, "to": 0}));
    let selected = client.call("select_pattern", json!({"pattern": pattern}));
    assert_eq!(selected["state"]["current_pattern"], pattern, "{selected}");
    client.call("show_panel", json!({"panel": "piano_roll"}));
    client.call("select_channel", json!({"channel": 1}));
    let ui = client.call("describe_ui", json!({}));
    assert_eq!(ui["kind"], "ui", "{ui}");
    assert_eq!(ui["current_pattern"], pattern, "{ui}");
    assert_eq!(ui["selected_channels"], json!([1]), "{ui}");
    assert_eq!(ui["open_panels"], json!(["piano_roll"]), "{ui}");
    assert_eq!(ui["engine"]["sample_rate"], 48_000, "{ui}");
    assert_eq!(ui["engine"]["last_callback_ms"], 3, "{ui}");
    assert_eq!(ui["engine"]["xruns"], 7, "{ui}");
    client.call(
        "open_piano_roll",
        json!({"channel": 1, "pattern": pattern, "at": 96, "key": 60}),
    );
    client.call("edit_pattern", json!({"pattern": pattern, "at": 48}));
    let channel = client.call("project_snapshot", json!({}))["channels"][0]["id"]
        .as_u64()
        .unwrap();
    client.call(
        "write_notes",
        json!({"pattern": pattern, "channel": channel,
               "notes": [{"start": 0, "length": 96, "key": 60, "glide": "slide", "release": 0.25,
                          "fine_pitch": 20.0, "group": 1, "bend": [[0, -1.5]]}]}),
    );
    client.call(
        "transpose_pattern",
        json!({"pattern": pattern, "semitones": 2}),
    );
    let detail = client.call("get_pattern", json!({"pattern": pattern}));
    assert_eq!(detail["lanes"][0]["notes"][0]["glide"], "slide", "{detail}");
    assert_eq!(detail["lanes"][0]["notes"][0]["release"], 0.25);
    assert_eq!(detail["lanes"][0]["notes"][0]["fine_pitch"], 20.0);
    assert_eq!(detail["lanes"][0]["notes"][0]["group"], 1);
    assert_eq!(detail["lanes"][0]["notes"][0]["bend"], json!([[0, -1.5]]));
    client.call(
        "set_edit_patterns_in",
        json!({"editor": "channel_rack", "scroll_to_position": false}),
    );
    client.call(
        "set_ghost_notes",
        json!({"show": false, "hidden_channels": [channel]}),
    );
    let ui = client.call("describe_ui", json!({}));
    assert_eq!(ui["ghost_notes"]["show"], false, "{ui}");
    assert_eq!(ui["ghost_notes"]["hidden_channels"][0], channel);
    let first_track = client.call("project_snapshot", json!({}))["tracks"][0]["id"]
        .as_u64()
        .unwrap();
    let marker = client.call("add_time_marker", json!({"at": 384, "name": "Drop"}))["marker"]
        .as_u64()
        .unwrap();
    client.call(
        "set_time_marker",
        json!({"marker": marker, "at": 768, "action": "skip", "signature": "6/8"}),
    );
    let markers = client.call("project_snapshot", json!({}))["markers"].clone();
    assert_eq!(markers[0]["signature"], "6/8", "{markers}");
    client.call("set_loop_region", json!({"start": 0, "end": 384}));
    client.call("clear_loop_region", json!({}));
    let on = client.call("set_performance_mode", json!({"enabled": true}));
    assert_eq!(on["state"]["performance"]["enabled"], true, "{on}");
    let grid = client.call(
        "set_launch_slot",
        json!({"track": first_track, "scene": 2, "mode": "gate",
               "content": {"type": "pattern", "pattern": pattern}}),
    );
    assert_eq!(
        grid["state"]["performance"]["slots"][0]["scene"], 2,
        "{grid}"
    );
    client.call("launch", json!({"action": "record"}));
    client.call(
        "launch",
        json!({"action": "press", "track": first_track, "scene": 2, "quantize": "beat"}),
    );
    let ui = client.call("describe_ui", json!({}));
    assert_eq!(ui["performance"]["tracks"][0]["scene"], 2, "{ui}");
    client.call("launch", json!({"action": "stop"}));
    let ui = client.call("describe_ui", json!({}));
    assert_eq!(ui["performance"]["tracks"], json!([]), "{ui}");
    let recorded = client.call("launch", json!({"action": "end_record"}));
    assert_eq!(recorded["clips"], json!([77]), "{recorded}");
    let track = client.call("add_playlist_track", json!({"index": 0}))["track"]
        .as_u64()
        .unwrap();
    client.call(
        "set_playlist_track",
        json!({"track": track, "setting": {"setting": "mode", "value": "audio"}}),
    );
    let clip = client.call(
        "place_pattern_clips",
        json!({"clips": [{"track": track, "pattern": pattern, "start": 0}]}),
    )["clips"][0]
        .as_u64()
        .unwrap();
    let resized = client.call(
        "resize_clips",
        json!({"resizes": [{"clip": clip, "length": 768}]}),
    );
    assert_eq!(resized["state"]["clips"][0]["length"], 768, "{resized}");
    client.call("make_clips_unique", json!({"clips": [clip]}));
    let chopped = client.call("chop_clips", json!({"clips": [clip], "grid": "bar"}));
    assert_eq!(chopped["clips"].as_array().unwrap().len(), 2, "{chopped}");
    client.call("solo_playlist_track", json!({"track": track}));
    client.call("auto_name_playlist_track", json!({"track": track}));
    client.call(
        "set_clip_source",
        json!({"clip": clip, "source": {"type": "pattern", "pattern": pattern, "offset": 24}}),
    );
    let audio = client.call(
        "place_audio_clip",
        json!({"track": track, "sample": clicks, "start": 768}),
    )["clip"]
        .as_u64()
        .unwrap();
    let faded = client.call(
        "set_audio_clip_fades",
        json!({"clip": audio, "fade_in": 12, "fade_in_curve": "equal_power"}),
    );
    assert_eq!(faded["clip"]["audio"]["fade_in"], 12, "{faded}");
    assert_eq!(faded["state"]["audio"]["fade_in_curve"], "equal_power");
    let stretched = client.call(
        "set_audio_clip_stretch",
        json!({"clip": audio, "stretch": {"mode": "ratio", "ratio": 1.5}, "cents": 50}),
    );
    assert_eq!(stretched["clip"]["audio"]["pitch_cents"], 50, "{stretched}");
    assert_eq!(stretched["clip"]["audio"]["stretch"]["ratio"], 1.5);
    let tape = client.call(
        "set_audio_clip_stretch",
        json!({"clip": audio, "varispeed": true, "reverse": true}),
    );
    assert_eq!(tape["clip"]["audio"]["varispeed"], true, "{tape}");
    let following = client.call(
        "set_audio_clip_stretch",
        json!({"clip": audio, "source_bpm": 100.0, "follow_tempo": true}),
    );
    let settings = &following["clip"]["audio"];
    assert_eq!(settings["stretch"]["source_bpm"], 100.0, "{following}");
    assert_eq!(tape["clip"]["audio"]["reverse"], true);
    let resampled = client.call(
        "set_audio_clip_stretch",
        json!({"clip": audio, "stretch_mode": "resample"}),
    );
    assert_eq!(
        resampled["clip"]["audio"]["stretch_mode"], "resample",
        "{resampled}"
    );
    let gained = client.call(
        "set_audio_clip_gain",
        json!({"clip": audio, "gain_db": -3.0}),
    );
    assert_eq!(gained["clip"]["audio"]["gain_db"], -3.0, "{gained}");
    let fitted = client.call(
        "fit_audio_clip_to_tempo",
        json!({"clip": audio, "source_bpm": 90.0}),
    );
    assert_eq!(
        fitted["clip"]["audio"]["stretch"]["source_bpm"], 90.0,
        "{fitted}"
    );
    let muted = client.call("set_clips_muted", json!({"clips": [audio], "muted": true}));
    assert_eq!(muted["state"]["clips"][0]["muted"], true, "{muted}");
    client.call("delete_time_marker", json!({"marker": marker}));
    client.call("clone_playlist_track", json!({"track": track}));
    client.call("delete_playlist_track", json!({"track": track}));

    let keyed = client.call(
        "set_mixer_send",
        json!({"track": 1, "to": 2, "level": 1.0, "sidechain": true}),
    );
    assert_eq!(keyed["state"]["sidechain_sends"], json!([2]), "{keyed}");
    let effect = client.call(
        "add_effect",
        json!({"track": 2, "processor": "openstudio.delay"}),
    );
    let slot = effect["slot"].as_u64().unwrap();
    for target in [
        json!({"target": "send_level", "track": 1, "to": 2}),
        json!({"target": "effect_mix", "slot": slot}),
        json!({"target": "effect_enabled", "slot": slot}),
    ] {
        let created = client.call(
            "create_automation",
            json!({"target": target,
                   "points": [{"time": 0, "value": 0.0}, {"time": 96, "value": 1.0}]}),
        );
        let automation = created["automation"].as_u64().unwrap();
        let detail = client.call("get_automation", json!({"automation": automation}));
        assert_eq!(detail["target"], target, "{detail}");
    }
    let controller = client.call("create_peak_controller", json!({"source": 1}))["controller"]
        .as_u64()
        .unwrap();
    let target = json!({"target": "mixer_volume", "track": 2});
    let linked = client.call(
        "link_peak_controller",
        json!({"controller": controller, "target": target}),
    );
    assert_eq!(
        linked["state"]["controller"]["targets"][0]["target"],
        target
    );
    client.call(
        "set_peak_controller",
        json!({"controller": controller, "setting": {"setting": "release_ms", "value": 80.0}}),
    );
    client.call(
        "unlink_peak_controller",
        json!({"controller": controller, "target": target}),
    );
    client.call("delete_peak_controller", json!({"controller": controller}));
    let xy = client.call(
        "create_internal_controller",
        json!({"kind": {"kind": "xy"}, "targets": [{"target": target, "output": 1}]}),
    )["controller"]
        .as_u64()
        .unwrap();
    client.call(
        "set_internal_controller",
        json!({"controller": xy, "setting": {"setting": "x", "value": 0.25}}),
    );
    client.call(
        "link_internal_controller",
        json!({"controller": xy, "target": target, "min": 0.1, "max": 0.9}),
    );
    client.call(
        "unlink_internal_controller",
        json!({"controller": xy, "target": target}),
    );
    client.call("delete_internal_controller", json!({"controller": xy}));

    let filled = client.call(
        "fill_steps",
        json!({"pattern": pattern, "channel": copy, "every": 4, "offset": 2, "key": 38}),
    );
    assert!(!filled["added"].as_array().unwrap().is_empty());
    // MIDI files and controller links go through the app's session.
    let midi = sandbox.path("live.mid");
    let exported = client.call("export_midi", json!({"path": midi, "pattern": pattern}));
    // One written note plus the filled steps.
    assert!(exported["notes"].as_u64().unwrap() > 1, "{exported}");
    let imported = client.call("import_midi", json!({"path": midi}));
    assert_eq!(imported["notes"], exported["notes"], "{imported}");
    client.call(
        "link_controller",
        json!({"cc": 74, "target": {"target": "channel_pan", "channel": channel},
               "feedback": true}),
    );
    client.call(
        "link_controller",
        json!({"cc": 75, "target": {"target": "transport_record"}, "pickup": true}),
    );
    let links = client.call("list_controller_links", json!({}));
    assert_eq!(links["links"][0]["cc"], 74, "{links}");
    assert_eq!(
        links["links"][1]["target"]["target"], "transport_record",
        "{links}"
    );
    assert_eq!(links["links"][1]["pickup"], true, "{links}");
    assert_eq!(links["links"][0]["feedback"], true, "{links}");
    assert_eq!(links["links"][1]["feedback"], false, "{links}");
    let dumped = client.call("dump_score_log", json!({"minutes": 2}));
    assert_eq!(dumped["notes"], 3, "{dumped}");
    assert_eq!(dumped["channel"], 1, "{dumped}");
    let slicer = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.slicer"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let sliced = client.call(
        "load_slicer_loop",
        json!({"channel": slicer, "sample": clicks}),
    );
    assert_eq!(
        sliced["starts_secs"].as_array().unwrap().len(),
        4,
        "{sliced}"
    );
    let dumped = client.call(
        "dump_slices",
        json!({"pattern": pattern, "channel": slicer}),
    );
    assert_eq!(dumped["notes"].as_array().unwrap().len(), 4, "{dumped}");
    let recut = client.call(
        "load_slicer_loop",
        json!({"channel": slicer,
               "slicing": {"mode": "markers", "starts_secs": [0.0, 0.5]}}),
    );
    assert_eq!(recut["starts_secs"], json!([0.0, 0.5]), "{recut}");
    let shuffled = client.call(
        "dump_slices",
        json!({"pattern": pattern, "channel": slicer, "shuffle": 1}),
    );
    assert_eq!(shuffled["notes"].as_array().unwrap().len(), 2, "{shuffled}");
    let pads = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.pads"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let pad = client.call(
        "load_drum_pad",
        json!({"channel": pads, "pad": 0, "sample": clicks}),
    );
    assert_eq!(pad["state"]["id"], pads, "readback: {pad}");
    let grain = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.grain"}),
    )["channel"]
        .as_u64()
        .unwrap();
    client.call(
        "load_grain_sample",
        json!({"channel": grain, "sample": clicks}),
    );
    let voice = sandbox.lib().join("Voice.wav");
    common::chop::write_voice(&voice);
    common::chop::check_chop_loop(&mut client, &voice);
    common::chop::check_voice_to_midi(&mut client, &voice);
    let filament = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.filament"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let loaded = client.call(
        "load_grain_sample",
        json!({"channel": filament, "sample": clicks}),
    );
    assert_eq!(loaded["state"]["id"], filament, "readback: {loaded}");
    client.call("play", json!({}));
    // Compose helpers never reach the app.
    client.call(
        "motif",
        json!({"key": {"root": "C", "scale": "major"}, "seed": 7}),
    );
    let kick = [1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0];
    let groove = client.call(
        "drum_groove",
        json!({"genre": "drill", "steps": 64, "grid": [{"lane": "kick", "steps": kick}]}),
    );
    assert_eq!(groove["fill_bars"], json!([3]), "{groove}");
    let bass = client.call(
        "bassline",
        json!({"chords": [{"root": "C#", "quality": "minor"}], "genre": "drill", "kick": kick}),
    );
    assert!(!bass["notes"].as_array().unwrap().is_empty());
    // The groove goes to the app as one batch.
    let written = client.call(
        "write_drum_groove",
        json!({"pattern": pattern, "genre": "drill", "steps": 64, "crash": true,
               "grid": [{"lane": "kick", "steps": kick}],
               "channels": [{"lane": "kick", "channel": grain, "key": 48}, {"lane": "crash", "channel": pads}]}),
    );
    assert_eq!(written["written"].as_array().unwrap().len(), 2, "{written}");
    assert_eq!(written["written"][0]["key"], 48, "{written}");
    // A section's own pattern goes to the app in the arrange batch.
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    let arranged = client.call(
        "arrange_sections",
        json!({"sections": [{"start": 0, "length": 384,
                             "patterns": [{"element": "drums", "pattern": pattern}]}],
               "parts": [{"element": "drums", "pattern": 999, "track": track}]}),
    );
    assert_eq!(arranged["clips_placed"], 1, "{arranged}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert_eq!(log[0], "hello");
    for expected in [
        "command:set_tempo",
        "command:set_swing",
        "command:set_mpe",
        "command:clone_channel",
        "command:move_channel",
        "command:assign_free_mixer_track",
        "command:fill_steps",
        "command:rename_channel_group",
        "command:load_slicer_loop",
        "command:dump_slices",
        "command:chop_pattern",
        "session",
        "command:load_drum_pad",
        "command:load_grain_sample",
        "command:create_pattern",
        "command:write_notes",
        "command:move_pattern",
        "live:select_pattern",
        "live:show_panel",
        "live:select_channel",
        "live:describe_ui",
        "live:open_piano_roll",
        "live:edit_pattern",
        "live:set_edit_patterns_in",
        "live:set_ghost_notes",
        "command:add_time_marker",
        "command:set_time_marker",
        "command:set_loop_region",
        "command:clear_loop_region",
        "command:set_performance_mode",
        "command:set_launch_slot",
        "live:launch",
        "command:add_playlist_track",
        "command:resize_clips",
        "command:make_clips_unique",
        "command:chop_clips",
        "command:solo_playlist_track",
        "command:transpose_pattern",
        "command:auto_name_playlist_track",
        "command:set_clip_source",
        "command:place_audio_clip",
        "command:set_audio_clip_fades",
        "command:set_audio_clip_stretch",
        "command:set_audio_clip_gain",
        "command:set_clips_muted",
        "command:delete_time_marker",
        "command:clone_playlist_track",
        "command:delete_playlist_track",
        "command:set_mixer_send",
        "command:create_peak_controller",
        "command:link_peak_controller",
        "command:set_peak_controller",
        "command:unlink_peak_controller",
        "command:delete_peak_controller",
        "command:create_internal_controller",
        "command:set_internal_controller",
        "command:link_internal_controller",
        "command:unlink_internal_controller",
        "command:delete_internal_controller",
        "command:import_midi",
        "command:link_controller",
        "live:dump_score_log",
        "batch",
        "live:play",
        "live:stop",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }

    // The app quit: the next edit fails clearly and the server goes headless,
    // refusing edits until a project is opened or created.
    let lost = client.try_call("set_tempo", json!({"bpm": 100.0}));
    assert!(
        lost.unwrap_err()
            .contains("connection to the FeatherDAW app was lost")
    );
    let status = client.call("connection_status", json!({}));
    assert_eq!(status["mode"], "headless");
    assert_eq!(status["needs_open"], true);
    let blocked = client.try_call("project_info", json!({}));
    assert!(blocked.unwrap_err().contains("open_project"));
    client.call("new_project", json!({"name": "After"}));
    let info = client.call("project_info", json!({}));
    assert_eq!(info["name"], "After");
}

#[test]
fn version_mismatch_is_an_error_not_a_fallback() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let app = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut writer = stream.try_clone().unwrap();
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line).unwrap();
        let request = decode_request(&line).unwrap();
        let reply = ResponseEnvelope::new(
            request.id,
            Ok(Response::Hello {
                protocol_version: PROTOCOL_VERSION + 1,
                live: true,
            }),
        );
        writer
            .write_all(encode_line(&reply).unwrap().as_bytes())
            .unwrap();
    });
    let mut client = Client::spawn(&sandbox);
    let error = client.try_call("connection_status", json!({})).unwrap_err();
    assert!(error.contains("Update FeatherDAW"), "{error}");
    app.join().unwrap();
}

#[test]
fn set_tools_plan_against_the_saved_file_in_live_mode() {
    let sandbox = Sandbox::new();
    let first = sandbox.write_tone("Track A.wav", 220.0, 3.0, 0.0);
    let second = sandbox.write_tone("Track B.wav", 330.0, 3.0, 0.0);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let request = json!({"tracks": [{"path": first}, {"path": second}],
                         "order": "as_given", "overlap_bars": 1.0});
    let unsaved = client.try_call("set_plan", request.clone()).unwrap_err();
    assert!(unsaved.contains("never been saved"), "{unsaved}");

    let project = sandbox.path("live.osp");
    client.call("save_project", json!({"path": project}));
    let built = client.call("set_build", request);
    let stages = built["planned"]["plan"]["stages"].as_array().unwrap().len();
    assert_eq!(built["applied"]["stages"].as_array().unwrap().len(), stages);

    let wav = sandbox.path("live.wav");
    let dirty = client
        .try_call("set_render", json!({"path": wav}))
        .unwrap_err();
    assert!(dirty.contains("unsaved changes"), "{dirty}");
    client.call("save_project", json!({}));
    let rendered = client.call("set_render", json!({"path": wav}));
    assert!(
        rendered["peak_dbfs"].as_f64().unwrap() > -40.0,
        "{rendered}"
    );
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    let batches = log.iter().filter(|seen| *seen == "batch").count();
    assert_eq!(batches, stages, "one batch per stage: {log:?}");
}

#[test]
fn reference_build_reaches_the_app_one_batch_per_stage() {
    let sandbox = Sandbox::new();
    let reference = sandbox.path("reference.wav");
    common::write_reference_song(&reference);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let request = json!({"path": reference, "options": {"bars": 8}});
    let unsaved = client
        .try_call("build_from_reference", request.clone())
        .unwrap_err();
    assert!(unsaved.contains("never been saved"), "{unsaved}");

    client.call("save_project", json!({"path": sandbox.path("live.osp")}));
    let built = client.call("build_from_reference", request);
    let stages = built["planned"]["plan"]["stages"].as_array().unwrap().len();
    assert_eq!(built["applied"]["stages"].as_array().unwrap().len(), stages);
    let batches_after_build = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|seen| *seen == "batch")
        .count();
    assert_eq!(batches_after_build, stages, "one batch per stage");

    // The app renders; unsaved changes only cost the named EQ targets.
    let compared = client.call("compare_to_reference", json!({"path": reference}));
    assert!(compared["score"].as_f64().unwrap() > 0.0, "{compared}");
    client.call("stop", json!({}));
    app.join().unwrap();
    let log = seen.lock().unwrap().clone();
    assert!(log.iter().any(|seen| seen == "session"), "{log:?}");
}

#[test]
fn headless_work_is_kept_when_the_app_starts_mid_session() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let mut client = Client::spawn(&sandbox);
    assert_eq!(
        client.call("connection_status", json!({}))["mode"],
        "headless"
    );
    client.call("set_tempo", json!({"bpm": 133.0}));

    // The app starts: it accepts connections but never gets a request.
    let listener = UnixListener::bind(&socket).unwrap();
    let edit = client.try_call("set_tempo", json!({"bpm": 90.0}));
    assert!(edit.unwrap_err().contains("headless work kept"));
    let target = sandbox.path("agent.osp");
    let save = client.try_call("save_project", json!({"path": target}));
    assert!(save.unwrap_err().contains("headless work kept"));
    assert!(!target.exists());
    let status = client.call("connection_status", json!({}));
    assert_eq!(status["mode"], "headless", "{status}");

    // The app quits: the kept project saves with the edit made before.
    drop(listener);
    std::fs::remove_file(&socket).unwrap();
    client.call("save_project", json!({"path": target}));
    client.call("new_project", json!({}));
    client.call("open_project", json!({"path": target}));
    assert_eq!(client.call("project_info", json!({}))["tempo_bpm"], 133.0);
}

#[test]
fn mixer_tools_reach_the_app_as_commands() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    client.call(
        "set_mixer_track",
        json!({"track": 2, "setting": {"setting": "stereo_separation", "value": 0.5}}),
    );
    let first = client.call(
        "add_effect",
        json!({"track": 2, "processor": "openstudio.reverb"}),
    )["slot"]
        .as_u64()
        .unwrap();
    client.call(
        "add_effect",
        json!({"track": 2, "processor": "openstudio.delay"}),
    );
    client.call("move_effect", json!({"slot": first, "index": 1}));
    client.call(
        "replace_effect",
        json!({"slot": first, "processor": "openstudio.eq"}),
    );
    client.call("unmute_all_mixer_tracks", json!({}));
    let track = client.call("get_mixer_track", json!({"track": 2}));
    assert_eq!(track["stereo_separation"], 0.5, "{track}");
    assert_eq!(track["effects"][1]["slot"], first);
    assert_eq!(track["effects"][1]["processor"], "openstudio.eq");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:set_mixer_track",
        "command:move_effect",
        "command:replace_effect",
        "command:unmute_all_mixer_tracks",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn trisquash_params_reach_the_app_and_read_back() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.trisquash"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let id_of = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .clone()
    };
    let wanted = [("Depth", 0.8), ("Time", 0.25), ("High Up Ratio", 6.0)];
    for (name, value) in wanted {
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id_of(name), "value": value}),
        );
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
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in ["command:add_effect", "command:set_processor_param"] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn grainhaze_freeze_and_pitch_reach_the_app_and_read_back() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.grainhaze"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let id_of = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .clone()
    };
    let wanted = [("Freeze", 1.0), ("Pitch", 12.0)];
    for (name, value) in wanted {
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id_of(name), "value": value}),
        );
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
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in ["command:add_effect", "command:set_processor_param"] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn descant_source_and_voices_reach_the_app_and_read_back() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.descant"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let id_of = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .clone()
    };
    let wanted = [
        ("Source", 1.0),
        ("Voice 2 On", 1.0),
        ("Voice 2 Semitones", 7.0),
    ];
    for (name, value) in wanted {
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id_of(name), "value": value}),
        );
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
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in ["command:add_effect", "command:set_processor_param"] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn atlas_layer_reaches_the_app_and_reads_back() {
    let sandbox = Sandbox::new();
    let kit = sandbox.lib().join("kit");
    std::fs::create_dir_all(&kit).unwrap();
    common::write_tone(&kit.join("tone.wav"), 440.0, 0.5, 1.0);
    let sfz = kit.join("tone.sfz");
    std::fs::write(&sfz, "<region> sample=tone.wav pitch_keycenter=69").unwrap();
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.atlas"}),
    )["channel"]
        .as_u64()
        .unwrap();
    client.call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "atlas_layer",
               "value": {"layer": 2, "patch": {"kind": "file", "path": sfz}}}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let source = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == channel)
        .unwrap()["source"]
        .clone();
    assert_eq!(
        source["layers"],
        json!(["Glass Keys", null, "tone.sfz", null]),
        "{source}"
    );
    client.call("stop", json!({}));
    app.join().unwrap();
    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:set_channel"),
        "set_channel not in {log:?}"
    );
}

#[test]
fn prism_wavetable_reaches_the_app_and_reads_back() {
    let sandbox = Sandbox::new();
    let table = sandbox.write_tone("Table.wav", 330.0, 0.2, 1.0);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.prism"}),
    )["channel"]
        .as_u64()
        .unwrap();
    client.call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "prism_wavetable",
               "value": {"oscillator": "a", "file": table}}}),
    );
    let outside = sandbox.path("outside.wav");
    common::write_tone(&outside, 330.0, 0.1, 1.0);
    let rejected = client.try_call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "prism_wavetable",
               "value": {"oscillator": "b", "file": outside}}}),
    );
    assert!(rejected.unwrap_err().contains("outside the library"));
    let snapshot = client.call("project_snapshot", json!({}));
    let source = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == channel)
        .unwrap()["source"]
        .clone();
    assert_eq!(source["layers"], json!(["Table.wav", null]), "{source}");
    client.call("stop", json!({}));
    app.join().unwrap();
    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:set_channel"),
        "set_channel not in {log:?}"
    );
}

#[test]
fn channel_icon_reaches_the_app_as_a_command() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let snapshot = client.call("project_snapshot", json!({}));
    let channel = snapshot["channels"][0]["id"].as_u64().unwrap();
    client.call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "icon", "value": "synth"}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["channels"][0]["icon"], "synth", "{snapshot}");
    client.call(
        "set_channel",
        json!({"channel": channel, "setting": {"setting": "mute_locked", "value": true}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["channels"][0]["mute_locked"], true, "{snapshot}");
    client.call("stop", json!({}));
    app.join().unwrap();
    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:set_channel"),
        "set_channel not in {log:?}"
    );
}

#[test]
fn convolver_impulse_reaches_the_app_as_a_command() {
    let sandbox = Sandbox::new();
    let impulse = sandbox.write_tone("Hall.wav", 700.0, 0.4, 8.0);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.convolver"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let loaded = client.call(
        "set_effect_impulse",
        json!({"slot": slot, "file": impulse, "stretch": 1.25}),
    );
    let choice = loaded["state"]["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["id"] == 0)
        .unwrap()
        .clone();
    assert_eq!(choice["display"], "Loaded file", "{loaded}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:set_effect_impulse"),
        "{log:?}"
    );
}

#[test]
fn chain_edits_reach_the_app_as_one_command() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.weave"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let edited = client.call(
        "edit_chain",
        json!({"owner": owner, "ops": [
            {"op": "add", "processor": "openstudio.crusher"},
            {"op": "connect", "from": 0, "to": 2},
            {"op": "connect", "from": 2, "to": 1, "gain_db": -6},
        ]}),
    );
    assert_eq!(edited["added"], json!([2]), "{edited}");
    let chain = &edited["state"]["chain"];
    assert_eq!(chain["cables"].as_array().unwrap().len(), 3, "{edited}");
    // Without ops the tool reads, which sends no command.
    let read = client.call("edit_chain", json!({"owner": owner}));
    assert_eq!(read["nodes"], chain["nodes"], "{read}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    let edits = log
        .iter()
        .filter(|seen| *seen == "command:edit_chain")
        .count();
    assert_eq!(edits, 1, "{log:?}");
}

#[test]
fn stutter_pattern_reaches_the_app_as_a_command() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.stutter"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let drawn = client.call(
        "set_stutter_pattern",
        json!({"slot": slot, "pattern": 3, "volume": [[0, 1], [1, 0]], "time": [[0, 0], [1, 0.5]]}),
    );
    assert!(drawn["state"]["params"].is_array(), "{drawn}");
    let slackline = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.slackline"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let drawn = client.call(
        "set_stutter_pattern",
        json!({"slot": slackline, "pattern": 36, "time": [[0, 1], [1, 0.5, 0.3]]}),
    );
    assert_eq!(drawn["state"]["owner"]["slot"], slackline, "{drawn}");
    let error = client
        .try_call("set_stutter_pattern", json!({"slot": slot, "pattern": 3}))
        .unwrap_err();
    assert!(error.contains("give volume, time or both"), "{error}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:set_stutter_pattern"),
        "{log:?}"
    );
}

#[test]
fn reelcut_note_switching_reaches_the_app() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 4, "processor": "openstudio.stutter"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    for (param, value) in [(5, 36.0), (6, 1.0), (7, 1.0), (8, 1.0)] {
        let set = client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
        assert_eq!(set["state"]["param"]["value"], value, "{set}");
    }
    let trigger = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let routed = client.call(
        "set_channel",
        json!({"channel": trigger, "setting": {"setting": "note_target", "value": 4}}),
    );
    assert_eq!(routed["state"]["voice"]["note_target"], 4, "{routed}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:add_effect",
        "command:set_processor_param",
        "command:set_channel",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn oversized_batches_are_refused_through_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let tempo = json!({"op": "set_tempo", "bpm": 128});
    let error = client
        .try_call(
            "apply_batch",
            json!({"commands": vec![tempo; MAX_BATCH_COMMANDS + 1]}),
        )
        .unwrap_err();
    assert!(error.contains("over the limit of 10000"), "{error}");
    client.call("stop", json!({}));
    app.join().unwrap();
    let log = seen.lock().unwrap().clone();
    assert!(log.iter().any(|seen| seen == "batch"), "{log:?}");
}

#[test]
fn floorline_is_added_and_set_through_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.floorline"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let drive = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Drive")
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    client.call(
        "set_processor_param",
        json!({"owner": owner, "param": drive, "value": 30.0}),
    );
    let after = client.call("get_processor_params", json!({"owner": owner}));
    let value = after["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["id"] == drive)
        .unwrap()["value"]
        .as_f64()
        .unwrap();
    assert!((value - 30.0).abs() < 1.0e-9, "{after}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for op in ["command:add_effect", "command:set_processor_param"] {
        assert!(log.iter().any(|seen| seen == op), "{op} missing: {log:?}");
    }
}

#[test]
fn tape_ducker_and_grit_are_added_and_set_through_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    for (processor, name, value) in [
        ("openstudio.tape", "Wow", 0.4),
        ("openstudio.ducker", "Depth", 0.6),
        ("openstudio.grit", "Punch", 4.0),
    ] {
        let slot = client.call("add_effect", json!({"track": 1, "processor": processor}))["slot"]
            .as_u64()
            .unwrap();
        let owner = json!({"owner": "effect", "slot": slot});
        let params = client.call("get_processor_params", json!({"owner": owner}));
        let id = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{processor} has no {name}: {params}"))["id"]
            .as_u64()
            .unwrap();
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
        let after = client.call("get_processor_params", json!({"owner": owner}));
        let read = after["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["id"] == id)
            .unwrap()["value"]
            .as_f64()
            .unwrap();
        assert!((read - value).abs() < 1.0e-9, "{processor}: {after}");
    }
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for op in ["command:add_effect", "command:set_processor_param"] {
        assert!(log.iter().any(|seen| seen == op), "{op} missing: {log:?}");
    }
}

#[test]
fn deesser_doubler_and_rider_are_added_and_set_through_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    for (processor, name, value) in [
        ("openstudio.deesser", "Threshold", -24.0),
        ("openstudio.doubler", "Width", 0.6),
        ("openstudio.rider", "Target", -20.0),
    ] {
        let slot = client.call("add_effect", json!({"track": 1, "processor": processor}))["slot"]
            .as_u64()
            .unwrap();
        let owner = json!({"owner": "effect", "slot": slot});
        let params = client.call("get_processor_params", json!({"owner": owner}));
        let id = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{processor} has no {name}: {params}"))["id"]
            .as_u64()
            .unwrap();
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
        let after = client.call("get_processor_params", json!({"owner": owner}));
        let read = after["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["id"] == id)
            .unwrap()["value"]
            .as_f64()
            .unwrap();
        assert!((read - value).abs() < 1.0e-9, "{processor}: {after}");
    }
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for op in ["command:add_effect", "command:set_processor_param"] {
        assert!(log.iter().any(|seen| seen == op), "{op} missing: {log:?}");
    }
}

#[test]
fn the_formant_shifter_is_added_and_set_through_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let processor = "openstudio.formant";
    let slot = client.call("add_effect", json!({"track": 1, "processor": processor}))["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    for (name, value) in [
        ("Formant", -4.0),
        ("Pitch", 3.0),
        ("Character", 0.5),
        ("Throat", -0.25),
        ("Mode", 1.0),
    ] {
        let id = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{processor} has no {name}: {params}"))["id"]
            .as_u64()
            .unwrap();
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
        let after = client.call("get_processor_params", json!({"owner": owner}));
        let read = after["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["id"] == id)
            .unwrap()["value"]
            .as_f64()
            .unwrap();
        assert!((read - value).abs() < 1.0e-9, "{name}: {after}");
    }
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for op in ["command:add_effect", "command:set_processor_param"] {
        assert!(log.iter().any(|seen| seen == op), "{op} missing: {log:?}");
    }
}

#[test]
fn reverb_pack_effects_are_added_and_set_through_the_app() {
    add_and_set_through_the_app(&REVERB_PACK);
}

#[test]
fn rotary_and_tremolo_are_added_and_set_through_the_app() {
    add_and_set_through_the_app(&MOTION_PACK);
}

/// Adds each effect through the fake app, sets the named parameter and
/// reads it back.
fn add_and_set_through_the_app(effects: &[(&str, &str, f64)]) {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    for &(processor, name, value) in effects {
        let slot = client.call("add_effect", json!({"track": 1, "processor": processor}))["slot"]
            .as_u64()
            .unwrap();
        let owner = json!({"owner": "effect", "slot": slot});
        let params = client.call("get_processor_params", json!({"owner": owner}));
        let id = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("{processor} has no {name}: {params}"))["id"]
            .as_u64()
            .unwrap();
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
        let after = client.call("get_processor_params", json!({"owner": owner}));
        let read = after["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["id"] == id)
            .unwrap()["value"]
            .as_f64()
            .unwrap();
        assert!((read - value).abs() < 1.0e-9, "{processor}: {after}");
    }
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for op in ["command:add_effect", "command:set_processor_param"] {
        assert!(log.iter().any(|seen| seen == op), "{op} missing: {log:?}");
    }
}

/// Reverb pack effects and a parameter of each to set by name.
const REVERB_PACK: [(&str, &str, f64); 3] = [
    ("openstudio.plate", "Decay", 4_000.0),
    ("openstudio.spring", "Drip", 0.8),
    ("openstudio.shimmer", "Pitch", 1.0),
];

/// Motion effects and a parameter of each to set by name.
const MOTION_PACK: [(&str, &str, f64); 3] = [
    ("openstudio.rotary", "Fast", 1.0),
    ("openstudio.rotary", "Horn ramp", 1_500.0),
    ("openstudio.tremolo", "Sync", 4.0),
];

#[test]
fn load_preset_reaches_the_app_as_a_command() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let listed = client.call(
        "list_presets",
        json!({"role": "pad", "processor": "openstudio.triosc"}),
    );
    let id = listed["presets"][0]["id"].as_str().unwrap().to_owned();
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.triosc"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let defaults = client.call("get_processor_params", json!({"owner": owner}));
    let loaded = client.call(
        "load_preset",
        json!({"owner": owner, "preset": {"kind": "factory", "id": id}}),
    );
    assert_ne!(loaded["state"]["params"], defaults["params"], "{loaded}");
    let wrong = client
        .try_call(
            "load_preset",
            json!({"owner": owner, "preset": {"kind": "factory",
                   "id": "Instruments/Synth/Velvet Pad"}}),
        )
        .unwrap_err();
    assert!(wrong.starts_with("invalid_argument"), "{wrong}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:load_preset"),
        "{log:?}"
    );
}

#[test]
fn thump_channel_and_param_reach_the_app_as_commands() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.thump", "preset": "Instruments/Thump/Jerk Deep Sub"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let body = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Body")
        .unwrap_or_else(|| panic!("{params}"))
        .clone();
    assert_eq!(body["value"], 0.5, "{params}");
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": body["id"], "value": 0.8}),
    );
    assert_eq!(set["state"]["param"]["value"], 0.8, "{set}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:add_instrument_channel",
        "command:set_processor_param",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn drawbar_channel_and_speed_switch_reach_the_app_as_commands() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.drawbar", "preset": "Instruments/Drawbar/Sunday Shout"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let speed = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Speed")
        .unwrap_or_else(|| panic!("{params}"))
        .clone();
    assert_eq!(speed["value"], 1.0, "{params}");
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": speed["id"], "value": 0.0}),
    );
    assert_eq!(set["state"]["param"]["value"], 0.0, "{set}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:add_instrument_channel",
        "command:set_processor_param",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn tines_channel_and_param_reach_the_app_as_commands() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.tines", "preset": "Instruments/Tines/Soft Tonebar"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let tine = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Tine")
        .unwrap_or_else(|| panic!("{params}"))
        .clone();
    assert_eq!(tine["value"], 0.25, "{params}");
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": tine["id"], "value": 0.9}),
    );
    assert_eq!(set["state"]["param"]["value"], 0.9, "{set}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:add_instrument_channel",
        "command:set_processor_param",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn bellwood_channel_and_sustain_switch_reach_the_app_as_commands() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.bellwood", "preset": "Instruments/Bellwood/Glass Bowl"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let sustain = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Sustain")
        .unwrap_or_else(|| panic!("{params}"))
        .clone();
    assert_eq!(sustain["value"], 1.0, "{params}");
    let set = client.call(
        "set_processor_param",
        json!({"owner": owner, "param": sustain["id"], "value": 0.0}),
    );
    assert_eq!(set["state"]["param"]["value"], 0.0, "{set}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:add_instrument_channel",
        "command:set_processor_param",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn atlas_preset_layers_reach_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let listed = client.call(
        "list_presets",
        json!({"role": "bell", "genre": "jerk", "processor": "openstudio.atlas"}),
    );
    let first = &listed["presets"][0];
    assert!(
        first["genres"]
            .as_array()
            .is_some_and(|genres| genres.contains(&json!("jerk"))),
        "{listed}"
    );
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.atlas"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    client.call(
        "load_preset",
        json!({"owner": owner, "preset": "Instruments/Atlas/Ghost Choir"}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let source = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == channel)
        .unwrap()["source"]
        .clone();
    assert_eq!(
        source["layers"],
        json!(["Air Choir", "Air Choir", null, null]),
        "{source}"
    );
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:load_preset"),
        "{log:?}"
    );
}

#[test]
fn prism_jerk_preset_reaches_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let listed = client.call(
        "list_presets",
        json!({"role": "arp", "genre": "jerk", "processor": "openstudio.prism"}),
    );
    let id = listed["presets"][0]["id"].as_str().unwrap().to_owned();
    assert!(id.starts_with("Instruments/Prism/"), "{listed}");
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.prism"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    client.call("load_preset", json!({"owner": owner, "preset": id}));
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:load_preset"),
        "{log:?}"
    );
}

#[test]
fn render_tools_reach_the_app_as_session_requests() {
    let sandbox = Sandbox::new();
    let first = sandbox.write_tone("Track A.wav", 220.0, 3.0, 0.0);
    let second = sandbox.write_tone("Track B.wav", 330.0, 3.0, 0.0);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let project = sandbox.path("live.osp");
    client.call("save_project", json!({"path": project}));
    client.call(
        "set_build",
        json!({"tracks": [{"path": first}, {"path": second}], "order": "as_given",
               "overlap_bars": 1.0}),
    );

    let mp3 = sandbox.path("live.mp3");
    let rendered = client.call("render_wav", json!({"path": mp3, "tail": "cut"}));
    assert!(rendered["peak"].as_f64().unwrap() > 0.0, "{rendered}");
    assert!(mp3.is_file());
    let stems_dir = sandbox.path("stems");
    std::fs::create_dir(&stems_dir).unwrap();
    let stems = client.call(
        "render_stems",
        json!({"dir": stems_dir, "bit_depth": "float32"}),
    );
    assert!(stems["stems"].as_array().unwrap().len() >= 2, "{stems}");
    let loud = client.call(
        "render_wav",
        json!({"path": sandbox.path("live loud.flac"), "dither": true,
               "level": {"loudness": {"lufs": -18.0}}}),
    );
    assert!(loud["loudness"]["integrated_lufs"].is_number(), "{loud}");
    assert!(
        loud["loudness"]["true_peak_dbtp"].as_f64().unwrap() <= -0.99,
        "{loud}"
    );

    let snapshot = client.call("project_snapshot", json!({}));
    let clip = snapshot["clips"][0].clone();
    let consolidated = client.call("consolidate_clips", json!({"clips": [clip["id"]]}));
    assert_eq!(consolidated["start"], clip["start"], "{consolidated}");
    let rendered_dir = sandbox.path("Rendered");
    assert!(rendered_dir.join("Consolidated 1.wav").is_file());
    client.call("undo", json!({}));
    assert_eq!(
        client.call("project_snapshot", json!({}))["clips"],
        snapshot["clips"]
    );
    let pattern = snapshot["patterns"][0]["id"].clone();
    let bounced = client.call(
        "bounce_pattern",
        json!({"pattern": pattern, "track": clip["track"], "start": 0}),
    );
    assert_eq!(bounced["replaced"], json!([]), "{bounced}");
    assert!(rendered_dir.join("Consolidated 2.wav").is_file());
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    let sessions = log.iter().filter(|seen| *seen == "session").count();
    // save, render, stems, consolidate, undo, bounce.
    assert!(sessions >= 6, "{log:?}");
}

#[test]
fn package_and_template_tools_reach_the_app_as_session_requests() {
    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Tone.wav", 220.0, 0.5, 4.0);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let templates = client.call("list_templates", json!({}));
    assert_eq!(templates["builtin"][4]["id"], "hip_hop", "{templates}");
    client.call(
        "new_from_template",
        json!({"template": {"kind": "builtin", "name": "house"}}),
    );
    assert_eq!(client.call("project_info", json!({}))["tempo_bpm"], 124.0);
    client.call("add_sampler_channel", json!({"sample": tone}));
    let zip = sandbox.path("live.zip");
    let exported = client.call("export_package", json!({"path": zip}));
    assert_eq!(exported["files"], 1, "{exported}");
    assert!(zip.is_file());
    let saved = client.call("save_template", json!({"name": "Live house"}));
    assert!(
        sandbox.config().join("templates/Live house.osp").is_file(),
        "{saved}"
    );
    client.call("save_project", json!({"path": sandbox.path("live.osp")}));
    let unpacked = sandbox.path("unpacked");
    let opened = client.call("open_package", json!({"path": zip, "dir": unpacked}));
    assert_eq!(opened["path"], json!(unpacked.join("live.osp")), "{opened}");
    let user = client.call("list_templates", json!({}));
    assert_eq!(user["user"], json!(["Live house"]), "{user}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    let sessions = log.iter().filter(|seen| *seen == "session").count();
    // list, new, export, save template, save, open, list.
    assert!(sessions >= 7, "{log:?}");
}

#[test]
fn voice_rules_and_layers_reach_the_app_and_read_back() {
    let sandbox = Sandbox::new();
    let hat = sandbox.write_tone("Hat.wav", 5_000.0, 0.2, 10.0);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let add = |client: &mut Client| {
        client.call("add_sampler_channel", json!({"sample": hat}))["channel"]
            .as_u64()
            .unwrap()
    };
    let (open, closed, solo) = (add(&mut client), add(&mut client), add(&mut client));
    for (channel, setting, value) in [
        (open, "cut_by", json!(1)),
        (closed, "cut", json!(1)),
        (closed, "mono", json!(true)),
        (closed, "swing_mix", json!(0.25)),
        (solo, "cut_itself", json!(true)),
        (
            open,
            "arp",
            json!({"direction": "sticky", "chord": "power"}),
        ),
    ] {
        client.call(
            "set_channel",
            json!({"channel": channel, "setting": {"setting": setting, "value": value}}),
        );
    }
    let layer = client.call("add_layer_channel", json!({"children": [open, closed]}))["channel"]
        .as_u64()
        .unwrap();
    let snapshot = client.call("project_snapshot", json!({}));
    let find = |id: u64| {
        snapshot["channels"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == id)
            .unwrap()
            .clone()
    };
    assert_eq!(find(open)["voice"]["cut_by"], 1);
    assert_eq!(find(open)["voice"]["arp"]["direction"], "sticky");
    assert_eq!(find(open)["voice"]["arp"]["chord"], "power");
    assert_eq!(find(closed)["voice"]["cut"], 1);
    assert_eq!(find(closed)["voice"]["mono"], true);
    assert_eq!(find(closed)["voice"]["swing_mix"], 0.25);
    assert_eq!(find(solo)["voice"]["cut_itself"], true);
    assert_eq!(find(solo)["voice"]["cut"], 2, "group 1 is the hats'");
    assert_eq!(find(solo)["voice"]["cut_by"], 2);
    assert_eq!(
        find(layer)["source"],
        json!({"type": "layer", "children": [open, closed]})
    );
    client.call("stop", json!({}));
    app.join().unwrap();
    let log = seen.lock().unwrap().clone();
    for expected in ["command:set_channel", "command:add_layer_channel"] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn recording_tools_reach_the_app() {
    let sandbox = Sandbox::new();
    let path = common::project_with_note_takes(&sandbox);
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    client.call(
        "set_record_filter",
        json!({
            "automation": true,
            "loop_takes": true,
            "punch": "range",
            "punch_start": 384,
            "punch_end": 768,
            "count_in": true,
            "count_in_bars": 2,
            "latency_offset_us": 1250
        }),
    );
    let ui = client.call("describe_ui", json!({}));
    assert_eq!(ui["record_filter"]["punch"]["mode"], "range", "{ui}");
    assert_eq!(ui["record_filter"]["punch"]["end"], 768, "{ui}");
    assert_eq!(ui["record_filter"]["count_in_bars"], 2, "{ui}");
    assert_eq!(ui["record_filter"]["latency_offset_us"], 1250, "{ui}");
    assert_eq!(ui["record_filter"]["automation"], true, "{ui}");
    assert_eq!(ui["record_filter"]["loop_takes"], true, "{ui}");
    assert_eq!(ui["record_filter"]["notes"], true, "{ui}");
    assert_eq!(ui["record_armed"], false, "{ui}");

    client.call("open_project", json!({"path": path}));
    client.call(
        "set_mixer_track",
        json!({"track": 1, "setting": {"setting": "monitor", "value": "on"}}),
    );
    client.call(
        "set_mixer_track",
        json!({"track": 1, "setting": {"setting": "input", "value": 0}}),
    );
    let track = client.call("get_mixer_track", json!({"track": 1}));
    assert_eq!(track["monitor"], "on", "{track}");
    assert_eq!(track["input"], 0, "{track}");
    let group = client.call("project_snapshot", json!({}))["takes"][0]["id"]
        .as_u64()
        .unwrap();
    client.call("select_take", json!({"group": group, "take": 0}));
    let snapshot = client.call("project_snapshot", json!({}));
    assert_eq!(snapshot["takes"][0]["active"], 0, "{snapshot}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "live:set_record_filter",
        "live:describe_ui",
        "command:set_mixer_track",
        "command:select_take",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn the_theme_is_read_and_set_in_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    let ui = client.call("describe_ui", json!({}));
    assert_eq!(ui["theme"], json!({"choice": "dark", "shown": "dark"}));
    let set = client.call("set_theme", json!({"theme": "lagoon"}));
    assert_eq!(set["state"]["theme"]["choice"], "lagoon", "{set}");
    let set = client.call("set_theme", json!({"theme": "system"}));
    assert_eq!(
        set["state"]["theme"],
        json!({"choice": "system", "shown": "light"}),
        "{set}"
    );
    assert!(
        client
            .try_call("set_theme", json!({"theme": "sepia"}))
            .is_err()
    );
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    let sets = log.iter().filter(|seen| *seen == "live:set_theme").count();
    assert_eq!(sets, 2, "{log:?}");
}

#[test]
fn sandbox_tools_reach_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    let ui = client.call("describe_ui", json!({}));
    assert_eq!(
        ui["plugins"],
        json!({
            "sandbox_default": false,
            "crashed": [{"owner": "channel", "channel": 1, "reason": "killed by signal 11"}],
        })
    );
    let on = client.call("set_sandbox_default", json!({"on": true}));
    assert_eq!(on["state"]["plugins"]["sandbox_default"], true, "{on}");
    let owner = json!({"owner": "channel", "channel": 1});
    let reloaded = client.call("reload_plugin", json!({"owner": owner}));
    assert_eq!(
        reloaded["state"]["plugins"]["crashed"],
        json!([]),
        "{reloaded}"
    );
    let slot = &client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.delay"}),
    )["slot"];
    let refused = client.try_call(
        "set_plugin_sandbox",
        json!({"owner": {"owner": "effect", "slot": slot}, "sandbox": true}),
    );
    assert!(refused.unwrap_err().contains("openstudio.delay"));
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "live:set_sandbox_default",
        "live:reload_plugin",
        "command:set_plugin_sandbox",
    ] {
        assert!(log.iter().any(|seen| seen == expected), "{log:?}");
    }
}

#[test]
fn audio_editor_and_visualizer_tools_reach_the_app() {
    let sandbox = Sandbox::new();
    let tone = sandbox.write_tone("Tone.wav", 220.0, 0.5, 4.0);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    client.call("open_audio_editor", json!({"path": tone}));
    let ui = client.call("describe_ui", json!({}));
    assert_eq!(ui["audio_editor_file"], json!(tone), "{ui}");
    assert!(
        ui["open_panels"]
            .as_array()
            .unwrap()
            .contains(&json!("audio_editor")),
        "{ui}"
    );
    let outside = sandbox.path("outside.wav");
    std::fs::copy(&tone, &outside).unwrap();
    let refused = client.try_call("open_audio_editor", json!({"path": outside}));
    assert!(refused.is_err(), "outside the library");

    let output = sandbox.path("live-edit.wav");
    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    let edited = client.call(
        "edit_audio_file",
        json!({"source": tone, "output": output,
               "ops": [{"op": "reverse"}, {"op": "fade_in", "range": {"start": 0, "end": 4800}}],
               "place": {"track": track, "start": 0}}),
    );
    assert_eq!(edited["frames"], 24000, "{edited}");
    assert!(edited["clip"].is_u64(), "{edited}");
    assert!(output.is_file());
    let shorter = sandbox.path("live-shorter.wav");
    let replaced = client.call(
        "edit_audio_file",
        json!({"output": shorter, "snap": true, "replace": {"clip": edited["clip"]},
               "ops": [{"op": "crossfade_loop", "fade": 4000}, {"op": "remove_dc"}]}),
    );
    assert_eq!(replaced["frames"], 20000, "{replaced}");
    assert!(shorter.is_file());

    let mixer = 1;
    let slot = client.call(
        "add_effect",
        json!({"track": mixer, "processor": "openstudio.visualizer"}),
    )["slot"]
        .clone();
    let readout = client.call("read_visualizer", json!({"slot": slot, "bands": 8}));
    assert_eq!(readout["bands"].as_array().unwrap().len(), 8, "{readout}");
    assert_eq!(readout["peak_db"][0], -6.0, "{readout}");
    let compressor = client.call(
        "add_effect",
        json!({"track": mixer, "processor": "openstudio.compressor"}),
    )["slot"]
        .clone();
    let meters = client.call("read_effect_meters", json!({"slot": compressor}));
    assert_eq!(meters["reduction_db"], 4.0, "{meters}");
    assert_eq!(meters["output_db"][0], -3.0, "{meters}");
    assert_eq!(meters["gains"][0]["label"], "Duck", "{meters}");
    assert_eq!(meters["gains"][0]["db"], -4.0, "{meters}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for kind in [
        "live:open_audio_editor",
        "live:read_visualizer",
        "live:read_effect_meters",
        "session",
        "live:describe_ui",
    ] {
        assert!(log.iter().any(|seen| seen == kind), "{kind}: {log:?}");
    }
}

#[test]
fn pitch_tools_reach_the_app() {
    let sandbox = Sandbox::new();
    let voice = sandbox.write_tone("Voice.wav", 220.0, 0.5, 1.0);
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    client.call("open_pitch_editor", json!({"path": voice}));
    let ui = client.call("describe_ui", json!({}));
    assert_eq!(ui["pitch_editor_file"], json!(voice), "{ui}");
    let panels = ui["open_panels"].as_array().unwrap();
    assert!(panels.contains(&json!("pitch_editor")), "{ui}");
    let outside = sandbox.path("outside.wav");
    std::fs::copy(&voice, &outside).unwrap();
    let refused = client.try_call("open_pitch_editor", json!({"path": outside}));
    assert!(refused.is_err(), "outside the library");

    let track = client.call("project_snapshot", json!({}))["tracks"][0]["id"].clone();
    let placed = client.call(
        "place_audio_clip",
        json!({"track": track, "sample": voice, "start": 0}),
    );
    let done = client.call(
        "edit_pitch",
        json!({"op": "render", "clip": placed["clip"], "edits": [{"semitones": 5}]}),
    );
    assert_eq!(done["clip"], placed["clip"], "{done}");
    assert!(done["path"].as_str().unwrap().ends_with("Voice tuned.wav"));
    let pitch = done["notes"][0]["pitch"].as_f64().unwrap();
    assert!((pitch - 62.0).abs() < 0.05, "{done}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for kind in ["live:open_pitch_editor", "session"] {
        assert!(log.iter().any(|seen| seen == kind), "{kind}: {log:?}");
    }
}

#[test]
fn synth_depth_params_reach_the_app_and_read_back() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    for (processor, name, value) in [
        ("openstudio.triosc", "Pitch Env Amount", 30.0),
        ("openstudio.prism", "A Detune Curve", 2.0),
        ("openstudio.prism", "C On", 1.0),
        ("openstudio.prism", "Macro 1", 0.5),
        ("openstudio.prism", "Hyper Mix", 0.75),
        ("openstudio.stack", "Unison Voices", 8.0),
    ] {
        let channel =
            client.call("add_instrument_channel", json!({"processor": processor}))["channel"]
                .as_u64()
                .unwrap();
        let owner = json!({"owner": "channel", "channel": channel});
        let params = client.call("get_processor_params", json!({"owner": owner}));
        let id = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .clone();
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id, "value": value}),
        );
        let read = client.call("get_processor_params", json!({"owner": owner}));
        let param = read["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap();
        assert_eq!(param["value"], value, "{processor}: {read}");
    }
    client.call("stop", json!({}));
    app.join().unwrap();
    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:set_processor_param"),
        "set_processor_param not in {log:?}"
    );
}

#[test]
fn undertow_submerge_reaches_the_app_as_commands() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 2, "processor": "openstudio.undertow"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let submerge = params["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Submerge")
        .unwrap()["id"]
        .as_u64()
        .unwrap();
    client.call(
        "set_processor_param",
        json!({"owner": owner, "param": submerge, "value": 0.5}),
    );
    let read = client.call("get_processor_params", json!({"owner": owner}));
    let value = read["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["id"] == submerge)
        .unwrap()["value"]
        .clone();
    assert_eq!(value, 0.5, "{read}");
    let automation = client.call(
        "create_automation",
        json!({"target": {"target": "processor_param", "owner": owner, "param": submerge},
               "points": [{"time": 0, "value": 0.0}, {"time": 768, "value": 1.0}]}),
    );
    assert_eq!(
        automation["state"]["automation"]["points"], 2,
        "{automation}"
    );
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:add_effect",
        "command:set_processor_param",
        "command:create_automation",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn dust_deck_wear_reaches_the_app_as_commands() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 2, "processor": "openstudio.dustdeck"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let id_of = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .as_u64()
            .unwrap()
    };
    let wear = id_of("Wear");
    let crackle = id_of("Crackle");
    for (param, value) in [(wear, 0.5), (crackle, 0.25)] {
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
    }
    let read = client.call("get_processor_params", json!({"owner": owner}));
    for (param, value) in [(wear, 0.5), (crackle, 0.25)] {
        let got = read["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["id"] == param)
            .unwrap()["value"]
            .clone();
        assert_eq!(got, value, "{read}");
    }
    let automation = client.call(
        "create_automation",
        json!({"target": {"target": "processor_param", "owner": owner, "param": wear},
               "points": [{"time": 0, "value": 0.0}, {"time": 768, "value": 1.0}]}),
    );
    assert_eq!(
        automation["state"]["automation"]["points"], 2,
        "{automation}"
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let pattern = snapshot["patterns"][0]["id"].clone();
    let events = client.call(
        "create_automation",
        json!({"target": {"target": "channel_volume", "channel": snapshot["channels"][0]["id"]},
               "points": [{"time": 0, "value": 0.2}, {"time": 96, "value": 0.9}],
               "pattern": pattern}),
    );
    assert_eq!(
        events["state"]["automation"]["pattern"], pattern,
        "{events}"
    );
    let owned = |client: &mut Client| {
        let snapshot = client.call("project_snapshot", json!({}));
        snapshot["automation"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|envelope| envelope["pattern"] == pattern)
            .count()
    };
    client.call("create_pattern", json!({}));
    client.call("delete_pattern", json!({"pattern": pattern}));
    assert_eq!(owned(&mut client), 0, "the envelope goes with its pattern");
    client.call("undo", json!({}));
    assert_eq!(owned(&mut client), 1, "undo restores both");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:add_effect",
        "command:set_processor_param",
        "command:create_automation",
        "command:delete_pattern",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn tideline_bands_reach_the_app_as_commands() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 2, "processor": "openstudio.tideline"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let id_of = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .as_u64()
            .unwrap()
    };
    let threshold = id_of("Band 3 Threshold");
    let dynamics = id_of("Band 3 Dynamics");
    for (param, value) in [(threshold, -32.0), (dynamics, 1.0)] {
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
    }
    let read = client.call("get_processor_params", json!({"owner": owner}));
    for (param, value) in [(threshold, -32.0), (dynamics, 1.0)] {
        let got = read["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|entry| entry["id"] == param)
            .unwrap()["value"]
            .clone();
        assert_eq!(got, value, "{read}");
    }
    let automation = client.call(
        "create_automation",
        json!({"target": {"target": "processor_param", "owner": owner, "param": threshold},
               "points": [{"time": 0, "value": 0.0}, {"time": 768, "value": 1.0}]}),
    );
    assert_eq!(
        automation["state"]["automation"]["points"], 2,
        "{automation}"
    );
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:add_effect",
        "command:set_processor_param",
        "command:create_automation",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn mix_analyze_takes_a_genre_against_the_saved_file_in_live_mode() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let beat = common::rap_beat(&sandbox, &mut client);
    client.call("save_project", json!({"path": sandbox.path("beat.osp")}));

    let jerk = client.call(
        "mix_analyze",
        json!({"genre": "jerk", "target_lufs": -11.0}),
    );
    for insert in [beat.kick, beat.bass, beat.snap] {
        assert_eq!(common::pan_after(&jerk, insert), 0.0, "insert {insert}");
    }
    let applied = client.call("mix_apply_suggestions", json!({"plan": jerk["plan"]}));
    let stages = jerk["plan"]["stages"].as_array().unwrap().len();
    assert_eq!(applied["stages"].as_array().unwrap().len(), stages);
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    let batches = log.iter().filter(|seen| *seen == "batch").count();
    assert_eq!(batches, stages, "one batch per stage: {log:?}");
}

#[test]
fn sampler_channels_take_sampler_params_live() {
    with_fake_app(common::checks::sampler_channel_params);
}

#[test]
fn choice_params_take_labels_live() {
    with_fake_app(|client, _| common::checks::choice_params_take_labels(client));
}

#[test]
fn preset_shapes_match_live() {
    with_fake_app(|client, _| common::checks::preset_shapes_match(client));
}

#[test]
fn unsaved_changes_need_discard_live() {
    with_fake_app(|client, _| common::checks::unsaved_changes_need_discard(client));
}

#[test]
fn empty_template_is_empty_live() {
    with_fake_app(|client, _| common::checks::empty_template_is_empty(client));
}

#[test]
fn flp_import_opens_untitled_live() {
    with_fake_app(common::checks::flp_import_opens_untitled);
}

#[test]
fn flp_import_stands_in_for_factory_samples_live() {
    with_fake_app(common::checks::flp_import_stands_in_for_factory_samples);
}

#[test]
fn edits_land_in_renders_live() {
    with_fake_app(common::checks::edits_land_in_renders);
}

#[test]
fn vocoder_talks_through_a_sidechain_synth_live() {
    with_fake_app(common::checks::vocoder_talks_through_a_sidechain_synth);
}

#[test]
fn params_carry_units_live() {
    with_fake_app(|client, _| common::checks::params_carry_units(client));
}

#[test]
fn style_effect_presets_load_live() {
    with_fake_app(|client, _| common::checks::style_effect_presets_load(client));
}

#[test]
fn prism_rage_presets_list_and_load_live() {
    with_fake_app(|client, _| common::checks::prism_rage_presets_list_and_load(client));
}

#[test]
fn genre_pack_presets_list_and_load_live() {
    with_fake_app(|client, _| common::checks::genre_pack_presets_list_and_load(client));
}

#[test]
fn genre_chains_place_new_effects_live() {
    with_fake_app(|client, _| common::checks::genre_chains_place_new_effects(client));
}

/// Connects to a fresh fake app, runs `check`, then stops the app.
fn with_fake_app(check: impl FnOnce(&mut Client, &Sandbox)) {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket, seen);
    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    check(&mut client, &sandbox);
    client.call("stop", json!({}));
    app.join().unwrap();
}

#[test]
fn sample_classes_and_roots_work_in_live_mode() {
    let sandbox = Sandbox::new();
    let kit = sandbox.write_class_kit();
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    common::check_class_kit(&mut client, &kit);
    client.call("stop", json!({}));
    app.join().unwrap();
}

#[test]
fn shimmer_cloud_and_smear_reach_the_app_and_read_back() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let settings = [
        (
            "openstudio.reverb",
            [("Mode", 1.0), ("Shimmer", 0.8), ("Shimmer pitch", 1.0)],
        ),
        (
            "openstudio.delay",
            [("Smear", 0.9), ("Feedback", 0.8), ("Diffusion", 0.5)],
        ),
    ];
    for (processor, values) in settings {
        let slot = client.call("add_effect", json!({"track": 2, "processor": processor}))["slot"]
            .as_u64()
            .unwrap();
        let owner = json!({"owner": "effect", "slot": slot});
        let params = client.call("get_processor_params", json!({"owner": owner}));
        let find = |params: &serde_json::Value, name: &str| {
            params["params"]
                .as_array()
                .unwrap()
                .iter()
                .find(|param| param["name"] == name)
                .unwrap_or_else(|| panic!("{processor} has no {name}"))
                .clone()
        };
        for (name, value) in values {
            let id = find(&params, name)["id"].as_u64().unwrap();
            client.call(
                "set_processor_param",
                json!({"owner": owner, "param": id, "value": value}),
            );
        }
        let after = client.call("get_processor_params", json!({"owner": owner}));
        for (name, value) in values {
            assert_eq!(find(&after, name)["value"], value, "{processor} {name}");
        }
        if processor == "openstudio.reverb" {
            assert_eq!(find(&after, "Mode")["display"], "Cloud");
            assert_eq!(find(&after, "Shimmer pitch")["display"], "+7");
        }
    }
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:set_processor_param"),
        "{log:?}"
    );
}

#[test]
fn shift_gate_steps_and_slicer_chop_reach_the_app_as_params() {
    // Shift: Gate is id 72, Step 5 Level is 81 + 2(5-1). Slicer: Chop Mode
    // is id 261, Slice 2 Formant is 263 + 2(2-1).
    const EDITS: [(&str, u32, f64); 4] = [
        ("effect", 72, 1.0),
        ("effect", 89, 0.25),
        ("channel", 261, 1.0),
        ("channel", 265, -3.0),
    ];
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.shift"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.slicer"}),
    )["channel"]
        .as_u64()
        .unwrap();
    for (kind, param, value) in EDITS {
        let owner = if kind == "effect" {
            json!({"owner": "effect", "slot": slot})
        } else {
            json!({"owner": "channel", "channel": channel})
        };
        let set = client.call(
            "set_processor_param",
            json!({"owner": owner, "param": param, "value": value}),
        );
        assert_eq!(set["state"]["param"]["value"], value, "{set}");
        let params = client.call("get_processor_params", json!({"owner": owner}));
        let read = params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == param)
            .unwrap()
            .clone();
        assert_eq!(read["value"], value, "{read}");
    }
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    let sent = log
        .iter()
        .filter(|seen| *seen == "command:set_processor_param")
        .count();
    assert_eq!(sent, EDITS.len(), "{log:?}");
}

#[test]
fn pattern_stats_and_render_report_reach_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let (pad, lead) = common::verse_and_drop(&sandbox, &mut client);
    common::check_verse_and_drop(&mut client, pad, lead);
    common::check_render_loudness_matches_report(&sandbox, &mut client);
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert!(log.iter().any(|seen| seen == "query"), "{log:?}");
    assert!(log.iter().any(|seen| seen == "session"), "{log:?}");
}

#[test]
fn prism_bass_preset_reaches_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let listed = client.call(
        "list_presets",
        json!({"role": "bass", "genre": "drill", "processor": "openstudio.prism"}),
    );
    assert!(
        listed["presets"]
            .as_array()
            .unwrap()
            .iter()
            .any(|item| item["id"] == "Instruments/Prism/Midnight Reese"),
        "{listed}"
    );
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.prism"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    client.call(
        "load_preset",
        json!({"owner": owner, "preset": "Instruments/Prism/Pressure Sub"}),
    );
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:load_preset"),
        "{log:?}"
    );
}

#[test]
fn pitch_correction_and_wet_recording_reach_the_app() {
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.pitch_corrector"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let params = client.call(
        "set_pitch_correction",
        json!({"slot": slot, "key": "A", "scale": "major", "retune_ms": 5.0}),
    );
    let value = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["value"]
            .as_f64()
            .unwrap()
    };
    assert_eq!(value("Key"), 9.0);
    assert_eq!(value("Scale"), 1.0);
    assert_eq!(value("Speed"), 5.0);
    client.call(
        "set_mixer_track",
        json!({"track": 1, "setting": {"setting": "record_wet", "value": true}}),
    );
    let track = client.call("get_mixer_track", json!({"track": 1}));
    assert_eq!(track["record_wet"], true, "{track}");
    client.call(
        "set_mixer_track",
        json!({"track": 1, "setting": {"setting": "icon", "value": "drums"}}),
    );
    let track = client.call("get_mixer_track", json!({"track": 1}));
    assert_eq!(track["icon"], "drums", "{track}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in ["command:add_effect", "batch", "command:set_mixer_track"] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn a_note_target_reaches_the_app_and_reads_back() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let melody = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth"}),
    )["channel"]
        .as_u64()
        .unwrap();
    client.call(
        "set_channel",
        json!({"channel": melody, "setting": {"setting": "note_target", "value": 4}}),
    );
    let slot = client.call(
        "add_effect",
        json!({"track": 4, "processor": "openstudio.pitch_corrector"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let params = client.call(
        "set_pitch_correction",
        json!({"slot": slot, "target": "midi", "no_note": "pass_through"}),
    );
    let value = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["value"]
            .as_f64()
            .unwrap()
    };
    assert_eq!(value("Target"), 1.0);
    assert_eq!(value("No note"), 1.0);
    let snapshot = client.call("project_snapshot", json!({}));
    let shown = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == melody)
        .unwrap()
        .clone();
    assert_eq!(shown["voice"]["note_target"], 4, "{shown}");
    client.call("stop", json!({}));
    app.join().unwrap();
    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:set_channel"),
        "{log:?}"
    );
}

#[test]
fn a_vocoder_in_midi_mode_takes_a_note_target_live() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let melody = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.synth"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let slot = client.call(
        "add_effect",
        json!({"track": 4, "processor": "openstudio.vocoder"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let params = client.call("get_processor_params", json!({"owner": owner}));
    let id_of = |name: &str| {
        params["params"]
            .as_array()
            .unwrap()
            .iter()
            .find(|param| param["name"] == name)
            .unwrap_or_else(|| panic!("no {name} in {params}"))["id"]
            .clone()
    };
    let wanted = [("Carrier source", 2.0), ("Glide", 80.0), ("Carrier", 4.0)];
    for (name, value) in wanted {
        client.call(
            "set_processor_param",
            json!({"owner": owner, "param": id_of(name), "value": value}),
        );
    }
    let read = client.call("get_processor_params", json!({"owner": owner}));
    let source = read["params"]
        .as_array()
        .unwrap()
        .iter()
        .find(|param| param["name"] == "Carrier source")
        .unwrap()
        .clone();
    assert_eq!(source["display"], "MIDI", "{source}");
    client.call(
        "set_channel",
        json!({"channel": melody, "setting": {"setting": "note_target", "value": 4}}),
    );
    let snapshot = client.call("project_snapshot", json!({}));
    let shown = snapshot["channels"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == melody)
        .unwrap()
        .clone();
    assert_eq!(shown["voice"]["note_target"], 4, "{shown}");
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    for expected in [
        "command:add_effect",
        "command:set_processor_param",
        "command:set_channel",
    ] {
        assert!(
            log.iter().any(|seen| seen == expected),
            "{expected} not in {log:?}"
        );
    }
}

#[test]
fn note_tools_edit_a_lane_live() {
    with_fake_app(|client, _| common::checks::note_tools_edit_a_lane(client));
}

#[test]
fn preset_tools_reach_the_app() {
    // The fake app runs in this process; keep its user presets out of the
    // real config folder.
    studio_utils::paths::isolate_config_dir();
    let sandbox = Sandbox::new();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let channel = client.call(
        "add_instrument_channel",
        json!({"processor": "openstudio.fm"}),
    )["channel"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "channel", "channel": channel});
    let defaults = client.call("get_processor_params", json!({"owner": owner}));
    let randomized = client.call(
        "randomize_processor",
        json!({"owner": owner, "amount": "subtle", "seed": 3}),
    );
    assert_ne!(
        randomized["state"]["params"], defaults["params"],
        "{randomized}"
    );
    let saved = client.call(
        "save_preset",
        json!({"owner": owner, "name": "Live Bell", "tags": ["bell"]}),
    );
    let path = saved["path"].as_str().unwrap().to_owned();
    assert!(std::path::Path::new(&path).is_file(), "{saved}");
    let file = json!({"kind": "file", "path": path});
    let renamed = client.call(
        "edit_preset",
        json!({"preset": file, "change": {"action": "rename", "name": "Live Bell 2"}}),
    );
    let renamed = renamed["path"].as_str().unwrap().to_owned();
    client.call(
        "edit_preset",
        json!({"preset": {"kind": "file", "path": renamed}, "change": {"action": "delete"}}),
    );
    assert!(!std::path::Path::new(&renamed).exists());
    client.call("stop", json!({}));
    app.join().unwrap();

    let log = seen.lock().unwrap().clone();
    assert!(
        log.iter().any(|seen| seen == "command:randomize_processor"),
        "{log:?}"
    );
    assert!(
        log.iter().filter(|seen| *seen == "session").count() >= 3,
        "{log:?}"
    );
}

#[test]
fn automation_lfo_fills_and_current_values_reach_the_app() {
    let sandbox = Sandbox::new();
    sandbox.write_library_config();
    let socket = sandbox.config().join(SOCKET_FILE_NAME);
    let listener = UnixListener::bind(&socket).unwrap();
    let seen: Seen = Arc::default();
    let app = fake_app(listener, socket.clone(), Arc::clone(&seen));

    let mut client = Client::spawn(&sandbox);
    assert_eq!(client.call("connection_status", json!({}))["mode"], "live");
    let slot = client.call(
        "add_effect",
        json!({"track": 1, "processor": "openstudio.delay"}),
    )["slot"]
        .as_u64()
        .unwrap();
    let owner = json!({"owner": "effect", "slot": slot});
    let created = client.call(
        "create_automation",
        json!({"target": {"target": "processor_param", "owner": owner, "param": 0}}),
    );
    let automation = created["automation"].as_u64().unwrap();
    assert_eq!(created["state"]["automation"]["points"], 2, "{created}");
    let filled = client.call(
        "set_automation_points",
        json!({"automation": automation, "lfo": {
            "start": 0, "end": 192, "shape": "triangle", "rate": 0.5, "phase": 0.25}}),
    );
    assert!(
        filled["state"]["automation"]["points"].as_u64().unwrap() > 2,
        "{filled}"
    );
    let detail = client.call("get_automation", json!({"automation": automation}));
    assert_eq!(detail["points"][0]["value"], 1.0, "{detail}");
    assert_eq!(detail["points"][0]["curve"], "single", "{detail}");
    client.call("stop", json!({}));
    app.join().unwrap();
    let log = seen.lock().unwrap().clone();
    for expected in ["command:create_automation", "command:set_automation_points"] {
        assert!(log.iter().any(|seen| seen == expected), "{log:?}");
    }
}

#[test]
fn stats_follow_channel_loops_live() {
    with_fake_app(common::checks::stats_follow_channel_loops);
}

#[test]
fn errors_say_where_and_how_live() {
    with_fake_app(common::checks::errors_say_where_and_how);
}

#[test]
fn bounce_without_a_file_asks_for_dir_live() {
    with_fake_app(|client, _| common::checks::bounce_without_a_file_asks_for_dir(client));
}

#[test]
fn new_items_read_back_by_name_live() {
    with_fake_app(|client, _| common::checks::new_items_read_back_by_name(client));
}

#[test]
fn flat_second_is_not_the_tonic_live() {
    with_fake_app(|client, _| common::checks::flat_second_is_not_the_tonic(client));
}

#[test]
fn check_mix_finds_a_buried_lead_live() {
    with_fake_app(common::checks::check_mix_finds_a_buried_lead);
}

#[test]
fn check_notes_finds_a_clash_live() {
    with_fake_app(common::checks::check_notes_finds_a_clash);
}

#[test]
fn audition_measures_sounds_live() {
    with_fake_app(common::checks::audition_measures_sounds);
}

#[test]
fn view_audio_returns_a_picture_live() {
    with_fake_app(common::checks::view_audio_returns_a_picture);
}

#[test]
fn params_set_by_name_live() {
    with_fake_app(|client, _| common::checks::params_set_by_name(client));
}
