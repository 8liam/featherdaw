#![allow(clippy::panic, reason = "test")]

use studio_core::{ChannelId, EditError, Tick};

use super::*;
use crate::command::{ChannelSetting, Command, NoteSpec, WriteMode};
use crate::error::ControlError;
use crate::query::Query;
use crate::schema::{command_schema, request_schema, response_schema};
use crate::session::LiveCommand;
use crate::view::Response;

#[test]
fn schemas_build() {
    for schema in [request_schema(), command_schema(), response_schema()] {
        let json = serde_json::to_string(&schema).unwrap();
        assert!(json.len() > 100);
    }
    let text = serde_json::to_string(&command_schema()).unwrap();
    assert!(text.contains("add_sampler_channel"));
    assert!(text.contains("write_notes"));
}

#[test]
fn request_decodes_from_client_json() {
    let line = r##"{"id":7,"payload":{"command":{"op":"write_notes","pattern":3,"channel":2,
        "notes":[{"start":0,"length":24,"key":60}]}}}"##
        .replace('\n', "");
    let request = decode_request(&line).unwrap();
    assert_eq!(request.id, RequestId(7));
    let RequestPayload::Command(Command::WriteNotes { notes, mode, .. }) = request.payload else {
        panic!("unexpected {:?}", request.payload);
    };
    assert_eq!(mode, WriteMode::Add);
    assert_eq!(
        notes,
        [NoteSpec {
            start: Tick(0),
            length: Tick(24),
            key: 60,
            velocity: None,
            pan: None,
            ..Default::default()
        }]
    );
}

#[test]
fn settings_and_colors_parse() {
    let line = r##"{"id":1,"payload":{"command":{"op":"set_channel","channel":4,
        "setting":{"setting":"color","value":"#ff8800"}}}}"##
        .replace('\n', "");
    let request = decode_request(&line).unwrap();
    assert!(matches!(
        request.payload,
        RequestPayload::Command(Command::SetChannel {
            channel: ChannelId(4),
            setting: ChannelSetting::Color(studio_core::Rgb(0xff8800)),
        })
    ));
    let bad = line.replace("#ff8800", "orange");
    assert!(matches!(decode_request(&bad), Err(ControlError::Json(_))));
}

#[test]
fn unknown_fields_are_rejected() {
    let line = r#"{"id":1,"payload":{"command":{"op":"set_tempo","bpm":120,"bmp":1}}}"#;
    assert!(decode_request(line).is_err());
}

#[test]
fn every_payload_kind_round_trips() {
    let payloads = [
        RequestPayload::Hello {
            protocol_version: config::PROTOCOL_VERSION,
        },
        RequestPayload::Status,
        RequestPayload::Command(Command::SetTempo { bpm: 128.0 }),
        RequestPayload::Batch {
            label: Some("Drop".into()),
            commands: vec![Command::AddPlaylistTrack {
                name: None,
                index: None,
            }],
        },
        RequestPayload::Query(Query::Snapshot),
        RequestPayload::Catalog(crate::catalog::CatalogQuery::Processors { kind: None }),
        RequestPayload::Library(crate::library::LibraryQuery::Folders),
        RequestPayload::Session(crate::session::SessionCommand::Undo),
        RequestPayload::Session(crate::session::SessionCommand::EditPitch {
            spec: serde_json::from_str(
                r#"{"op": "render", "clip": 4, "scale": "minor", "edits": [{"note": 1, "key": 60}]}"#,
            )
            .unwrap(),
        }),
        RequestPayload::Live(LiveCommand::Play),
        RequestPayload::Live(LiveCommand::DescribeUi),
        RequestPayload::Live(LiveCommand::SetTheme {
            theme: crate::model::ThemeSpec::Lagoon,
        }),
    ];
    for (id, payload) in payloads.into_iter().enumerate() {
        let request = Request {
            id: RequestId(id as u64),
            payload,
        };
        let line = encode_line(&request).unwrap();
        assert_eq!(line.matches('\n').count(), 1);
        assert_eq!(decode_request(&line).unwrap(), request);
    }
}

#[test]
fn envelopes_carry_results_and_codes() {
    let ok = ResponseEnvelope::new(RequestId(1), Ok(Response::Done));
    let line = encode_line(&ok).unwrap();
    assert_eq!(decode_response(&line).unwrap(), ok);
    let missing = ResponseEnvelope::new(
        RequestId(2),
        Err(EditError::ChannelNotFound(ChannelId(9)).into()),
    );
    let Outcome::Error(error) = missing.result else {
        panic!("expected an error");
    };
    assert_eq!(error.code, ErrorCode::NotFound);
    assert_eq!(ControlError::LiveOnly.code(), ErrorCode::LiveOnly);
}

#[test]
fn overlong_lines_are_rejected() {
    let line = "x".repeat(config::MAX_LINE_BYTES + 1);
    assert!(matches!(
        decode_request(&line),
        Err(ControlError::LineTooLong(_))
    ));
}

#[test]
fn socket_lives_in_the_config_dir() {
    studio_utils::paths::isolate_config_dir();
    let path = socket_path().unwrap();
    assert_eq!(path.file_name().unwrap(), config::SOCKET_FILE_NAME);
    assert_eq!(
        path.parent().unwrap(),
        studio_utils::paths::config_dir().unwrap()
    );
}

#[test]
fn rich_responses_round_trip() {
    let mut project = studio_core::Project::new_default();
    let added = crate::apply::apply(
        &mut project,
        Command::AddEffect {
            track: studio_core::MixerTrackIndex(1),
            processor: studio_plugin::builtin::REVERB_ID.into(),
            index: None,
        },
    )
    .unwrap();
    assert!(matches!(added.response, Response::EffectAdded { .. }));
    for read in [
        Query::Snapshot,
        Query::MixerTrack {
            track: studio_core::MixerTrackIndex(1),
        },
    ] {
        let response = crate::query::query(&project, read).unwrap();
        let envelope = ResponseEnvelope::new(RequestId(3), Ok(response));
        let line = encode_line(&envelope).unwrap();
        assert_eq!(decode_response(&line).unwrap(), envelope);
    }
}

#[test]
fn ui_view_round_trips() {
    let view = crate::view::UiView {
        current_pattern: studio_core::PatternId(5),
        current_pattern_name: Some("Pattern 1".into()),
        selected_channels: vec![ChannelId(2)],
        open_panels: vec![
            crate::model::PanelSpec::PianoRoll,
            crate::model::PanelSpec::AudioEditor,
            crate::model::PanelSpec::PitchEditor,
        ],
        play_mode: crate::model::PlayModeSpec::Song,
        playing: true,
        playhead: studio_core::Tick(384),
        tempo_bpm: 128.0,
        record_armed: true,
        record_filter: crate::view::RecordFilterView {
            automation: true,
            ..Default::default()
        },
        audio_editor_file: Some("/tmp/take.wav".into()),
        pitch_editor_file: Some("/tmp/vox.wav".into()),
        engine: Some(crate::view::EngineHealth {
            device: Some("Speakers".into()),
            running: true,
            sample_rate: 48_000,
            last_callback_ms: Some(4),
            master_peak_db: -6.0,
            xruns: 2,
            missing_device: Some("Interface".into()),
        }),
        performance: Some(crate::view::LaunchesView {
            recording: true,
            tracks: vec![crate::view::LaunchedTrackView {
                track: studio_core::PlaylistTrackId(4),
                scene: Some(1),
                queued: Some(crate::view::QueuedLaunchView {
                    scene: None,
                    at: studio_core::Tick(768),
                }),
            }],
        }),
        theme: crate::view::ThemeView {
            choice: crate::model::ThemeSpec::System,
            shown: crate::model::ThemeSpec::Light,
        },
        ghost_notes: crate::view::GhostNotesView {
            show: false,
            hidden_channels: vec![ChannelId(3)],
        },
        plugins: crate::view::PluginsView {
            sandbox_default: true,
            crashed: vec![crate::view::CrashedPluginView {
                owner: crate::model::ProcessorOwner::Channel {
                    channel: ChannelId(3),
                },
                reason: "ended".into(),
            }],
        },
    };
    let envelope = ResponseEnvelope::new(RequestId(4), Ok(Response::Ui(view)));
    let line = encode_line(&envelope).unwrap();
    assert!(line.contains(r#""kind":"ui""#), "{line}");
    assert!(line.contains(r#""running":true"#), "{line}");
    assert_eq!(decode_response(&line).unwrap(), envelope);
}

#[test]
fn a_status_without_engine_health_still_decodes() {
    let line = r#"{"id":5,"result":{"ok":{"kind":"status","path":null,"dirty":false,"undo_steps":0,"live":false}}}"#;
    let Outcome::Ok(response) = decode_response(line).unwrap().result else {
        panic!("not ok");
    };
    let Response::Status(status) = *response else {
        panic!("not a status");
    };
    assert_eq!(status.engine, None);
}
