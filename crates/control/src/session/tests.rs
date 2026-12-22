#![allow(clippy::panic, reason = "test")]

use std::sync::Arc;

use studio_library::{LibraryConfig, LibraryFolder, LibraryFolderId};
use studio_plugin::Registry;

use super::*;
use crate::catalog::CatalogQuery;
use crate::command::{Command, PresetChange, PresetSpec};
use crate::error::ControlError;
use crate::library::{Library, LibraryQuery};
use crate::model::{PanelSpec, ProcessorKindSpec, ProcessorOwner};
use crate::protocol::RequestPayload;
use crate::protocol::config::PROTOCOL_VERSION;
use crate::test_support::{write_flp, write_wav};
use crate::view::{EntryKindView, Response};

fn session() -> Session {
    Session::new(Arc::new(Registry::with_builtins()))
}

#[test]
fn live_requests_need_the_app() {
    let mut session = session();
    for live in [
        LiveCommand::Play,
        LiveCommand::ShowPanel {
            panel: PanelSpec::PianoRoll,
        },
        LiveCommand::SelectChannel {
            channel: studio_core::ChannelId(1),
        },
        LiveCommand::OpenPianoRoll {
            channel: studio_core::ChannelId(1),
            pattern: None,
            at: Some(studio_core::Tick(96)),
            key: None,
        },
        LiveCommand::EditPattern {
            pattern: studio_core::PatternId(1),
            alternate: false,
            at: None,
        },
        LiveCommand::SetEditPatternsIn {
            editor: crate::PatternEditorSpec::ChannelRack,
            scroll_to_position: Some(false),
        },
        LiveCommand::DumpScoreLog { minutes: Some(5) },
        LiveCommand::SetGhostNotes {
            show: Some(false),
            hidden_channels: None,
        },
        LiveCommand::SetTheme {
            theme: crate::model::ThemeSpec::Light,
        },
    ] {
        let result = session.handle(RequestPayload::Live(live));
        assert!(matches!(result, Err(ControlError::LiveOnly)));
    }
}

#[test]
fn hello_checks_the_version() {
    let mut session = session();
    let ok = session.handle(RequestPayload::Hello {
        protocol_version: PROTOCOL_VERSION,
    });
    assert!(matches!(ok, Ok(Response::Hello { live: false, .. })));
    let mismatch = session.handle(RequestPayload::Hello {
        protocol_version: PROTOCOL_VERSION + 1,
    });
    assert!(matches!(
        mismatch,
        Err(ControlError::ProtocolVersion { .. })
    ));
}

#[test]
fn save_needs_a_path_then_remembers_it() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session();
    let save = |path| RequestPayload::Session(SessionCommand::Save { path });
    assert!(matches!(
        session.handle(save(None)),
        Err(ControlError::NoPath)
    ));
    session
        .handle(RequestPayload::Command(Command::SetTempo { bpm: 100.0 }))
        .unwrap();
    assert!(session.is_dirty());
    let file = dir.path().join("song.osp");
    session.handle(save(Some(file.clone()))).unwrap();
    assert!(!session.is_dirty());
    assert_eq!(session.path(), Some(file.as_path()));
    session.handle(save(None)).unwrap();

    let mut reopened = Session::new(Arc::new(Registry::with_builtins()));
    reopened
        .handle(RequestPayload::Session(SessionCommand::Open { path: file }))
        .unwrap();
    assert_eq!(reopened.project().tempo.0, 100.0);
}

#[test]
fn undo_and_redo() {
    let mut session = session();
    session
        .handle(RequestPayload::Command(Command::SetTempo { bpm: 90.0 }))
        .unwrap();
    let undo = session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert!(matches!(undo, Response::History { label: Some(_) }));
    assert_eq!(session.project().tempo.0, studio_core::DEFAULT_TEMPO);
    session
        .handle(RequestPayload::Session(SessionCommand::Redo))
        .unwrap();
    assert_eq!(session.project().tempo.0, 90.0);
}

#[test]
fn unknown_processors_are_rejected_before_apply() {
    let mut session = session();
    let result = session.handle(RequestPayload::Command(Command::AddEffect {
        track: studio_core::MixerTrackIndex(1),
        processor: "openstudio.nope".into(),
        index: None,
    }));
    assert!(matches!(result, Err(ControlError::UnknownProcessor(_))));
    assert!(session.project().mixer.tracks[1].effects.is_empty());
    let result = session.handle(RequestPayload::Command(Command::AddEffect {
        track: studio_core::MixerTrackIndex(1),
        processor: studio_plugin::builtin::SYNTH_ID.into(),
        index: None,
    }));
    assert!(matches!(
        result,
        Err(ControlError::WrongProcessorKind {
            wanted: "effect",
            ..
        })
    ));
    assert!(session.project().mixer.tracks[1].effects.is_empty());
}

#[test]
fn catalog_lists_effects_and_their_params() {
    let mut session = session();
    let listed = session
        .handle(RequestPayload::Catalog(CatalogQuery::Processors {
            kind: Some(ProcessorKindSpec::Effect),
        }))
        .unwrap();
    let Response::Processors { processors } = listed else {
        panic!("unexpected {listed:?}");
    };
    assert!(
        processors
            .iter()
            .all(|p| p.kind == ProcessorKindSpec::Effect)
    );
    let reverb = studio_plugin::builtin::REVERB_ID;
    assert!(processors.iter().any(|p| p.id == reverb));

    let added = session
        .handle(RequestPayload::Command(Command::AddEffect {
            track: studio_core::MixerTrackIndex(1),
            processor: reverb.into(),
            index: None,
        }))
        .unwrap();
    let Response::EffectAdded { slot } = added else {
        panic!("unexpected {added:?}");
    };
    let params = session
        .handle(RequestPayload::Catalog(CatalogQuery::OwnerParams {
            owner: ProcessorOwner::Effect { slot },
        }))
        .unwrap();
    let Response::Params { params } = params else {
        panic!("unexpected {params:?}");
    };
    let first = params.first().unwrap();
    let out_of_range = session.handle(RequestPayload::Command(Command::SetProcessorParam {
        owner: ProcessorOwner::Effect { slot },
        param: first.id,
        value: Some(first.max + 1.0),
    }));
    assert!(matches!(out_of_range, Err(ControlError::Invalid(_))));
    session
        .handle(RequestPayload::Command(Command::SetProcessorParam {
            owner: ProcessorOwner::Effect { slot },
            param: first.id,
            value: Some(first.max),
        }))
        .unwrap();
}

#[test]
fn library_search_and_browse_stay_inside_folders() {
    let dir = tempfile::tempdir().unwrap();
    let drums = dir.path().join("drums");
    std::fs::create_dir(&drums).unwrap();
    write_wav(&drums, "kick_808.wav", 480);
    write_wav(&drums, "snare.wav", 480);
    let config = LibraryConfig {
        folders: vec![LibraryFolder {
            id: LibraryFolderId(1),
            path: dir.path().to_path_buf(),
            display_name: "Samples".into(),
        }],
    };
    let mut session = session().with_library(Library::scan(config));
    let found = session
        .handle(RequestPayload::Library(LibraryQuery::Search {
            text: "kick".into(),
            limit: None,
        }))
        .unwrap();
    let Response::LibraryEntries { entries, truncated } = found else {
        panic!("unexpected {found:?}");
    };
    assert!(!truncated);
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].name, "kick_808.wav");

    let listed = session
        .handle(RequestPayload::Library(LibraryQuery::Browse {
            path: drums,
        }))
        .unwrap();
    let Response::LibraryEntries { entries, .. } = listed else {
        panic!("unexpected {listed:?}");
    };
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().all(|e| e.kind == EntryKindView::Audio));

    let outside = session.handle(RequestPayload::Library(LibraryQuery::Browse {
        path: std::env::temp_dir(),
    }));
    assert!(matches!(outside, Err(ControlError::OutsideLibrary(_))));
}

#[test]
fn open_and_new_refuse_unsaved_changes() {
    let mut session = session();
    session
        .handle(RequestPayload::Command(Command::SetTempo { bpm: 100.0 }))
        .unwrap();
    let new = session.handle(RequestPayload::Session(SessionCommand::New {
        name: None,
        discard_unsaved: false,
    }));
    let error = new.unwrap_err();
    assert!(matches!(error, ControlError::UnsavedNew));
    assert!(error.to_string().contains("discard_unsaved"), "{error}");
    let open = session.handle(RequestPayload::Session(SessionCommand::Open {
        path: "/nowhere/song.osp".into(),
    }));
    let error = open.unwrap_err();
    assert_eq!(error.code(), crate::ErrorCode::Unavailable);
    assert_eq!(session.project().tempo.0, 100.0);
}

#[test]
fn imports_flp_as_an_untitled_project() {
    let dir = tempfile::tempdir().unwrap();
    let path = write_flp(dir.path(), "Old.flp");
    let mut session = session();
    let response = session
        .handle(RequestPayload::Session(SessionCommand::ImportFlp {
            path: path.clone(),
            discard_unsaved: false,
        }))
        .unwrap();
    let Response::FlpImported {
        channels,
        patterns,
        clips,
        ..
    } = response
    else {
        panic!("unexpected {response:?}");
    };
    assert_eq!((channels, patterns, clips), (1, 1, 0));
    assert_eq!(session.path(), None);
    assert!(!session.is_dirty());
    assert_eq!(session.project().tempo.0, 120.0);
    assert_eq!(session.project().channels[0].name, "Kick");

    session
        .handle(RequestPayload::Command(Command::SetTempo { bpm: 90.0 }))
        .unwrap();
    let refused = session.handle(RequestPayload::Session(SessionCommand::ImportFlp {
        path: path.clone(),
        discard_unsaved: false,
    }));
    assert!(matches!(refused, Err(ControlError::UnsavedNew)));
    session
        .handle(RequestPayload::Session(SessionCommand::ImportFlp {
            path,
            discard_unsaved: true,
        }))
        .unwrap();
    for bad in ["Old.flp", "/nowhere/song.osp"] {
        let error = session
            .handle(RequestPayload::Session(SessionCommand::ImportFlp {
                path: bad.into(),
                discard_unsaved: true,
            }))
            .unwrap_err();
        assert!(error.to_string().contains(".flp"), "{error}");
    }
}

#[test]
fn midi_export_then_import_round_trips_through_the_session() {
    let dir = tempfile::tempdir().unwrap();
    let mut session = session();
    let pattern = session.project().patterns[0].id;
    let channel = session.project().channels[0].id;
    let notes = vec![
        crate::NoteSpec {
            start: studio_core::Tick(0),
            length: studio_core::Tick(96),
            key: 60,
            velocity: Some(0.5),
            pan: None,
            release: None,
            mod_x: None,
            mod_y: None,
            glide: None,
            color: None,
            fine_pitch: None,
            group: None,
            accent: false,
        },
        crate::NoteSpec {
            start: studio_core::Tick(192),
            length: studio_core::Tick(48),
            key: 67,
            velocity: Some(1.0),
            pan: None,
            release: None,
            mod_x: None,
            mod_y: None,
            glide: None,
            color: None,
            fine_pitch: None,
            group: None,
            accent: false,
        },
    ];
    session
        .handle(RequestPayload::Command(Command::WriteNotes {
            pattern,
            channel,
            notes,
            mode: crate::WriteMode::Add,
        }))
        .unwrap();
    let path = dir.path().join("out.mid");
    let exported = session
        .handle(RequestPayload::Session(SessionCommand::ExportMidi {
            path: path.clone(),
            pattern: Some(pattern),
        }))
        .unwrap();
    assert_eq!(
        exported,
        Response::MidiExported {
            path: path.clone(),
            tracks: 1,
            notes: 2
        }
    );
    let missing = session.handle(RequestPayload::Session(SessionCommand::ExportMidi {
        path: dir.path().join("x.mid"),
        pattern: Some(studio_core::PatternId(9999)),
    }));
    assert!(missing.is_err());
    let relative = session.handle(RequestPayload::Session(SessionCommand::ExportMidi {
        path: "x.mid".into(),
        pattern: None,
    }));
    assert!(relative.is_err());

    let imported = session
        .handle(RequestPayload::Command(Command::ImportMidi {
            path,
            channel: None,
            pattern: None,
            processor: None,
            replace: false,
            set_tempo: None,
        }))
        .unwrap();
    let Response::MidiImported {
        pattern: new_pattern,
        channels,
        notes,
        ..
    } = imported
    else {
        panic!("unexpected {imported:?}");
    };
    assert_eq!(notes, 2);
    assert_eq!(channels.len(), 1);
    let project = session.project();
    let lane = project
        .pattern(new_pattern)
        .unwrap()
        .lane(channels[0])
        .unwrap();
    let got: Vec<_> = lane
        .notes
        .iter()
        .map(|note| (note.start.0, note.length.0, note.key))
        .collect();
    assert_eq!(got, vec![(0, 96, 60), (192, 48, 67)]);
    assert!((lane.notes[0].velocity - 0.5).abs() < 0.01);
    assert_eq!(project.pattern(new_pattern).unwrap().name, "out");
    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert!(session.project().pattern(new_pattern).is_none());
}

#[test]
fn sampler_channels_expose_and_take_sampler_params() {
    let dir = tempfile::tempdir().unwrap();
    let kick = write_wav(dir.path(), "kick.wav", 480);
    let mut session = session();
    let added = session
        .handle(RequestPayload::Command(Command::AddSamplerChannel {
            name: None,
            sample: kick,
            mixer_track: None,
            root_key: Some(48),
        }))
        .unwrap();
    let Response::ChannelAdded { channel, .. } = added else {
        panic!("unexpected {added:?}");
    };
    let owner = ProcessorOwner::Channel { channel };
    let read = |session: &mut Session| match session
        .handle(RequestPayload::Catalog(CatalogQuery::OwnerParams { owner }))
        .unwrap()
    {
        Response::Params { params } => params,
        other => panic!("unexpected {other:?}"),
    };
    let params = read(&mut session);
    let root = params.iter().find(|p| p.name == "Root Key (MIDI)").unwrap();
    assert_eq!(root.value, 48.0);
    for (name, value) in [("Sustain", 1.0), ("Level", 1.0)] {
        let param = params.iter().find(|p| p.name == name).unwrap();
        assert_eq!(param.value, value, "{name}");
    }
    let reverse = params.iter().find(|p| p.name == "Reverse").unwrap().id;
    session
        .handle(RequestPayload::Command(Command::SetProcessorParam {
            owner,
            param: reverse,
            value: Some(1.0),
        }))
        .unwrap();
    let config = session.project().processor(owner.into()).unwrap();
    assert_eq!(
        config.processor.as_str(),
        studio_plugin::builtin::SAMPLER_ID
    );
    assert_eq!(
        config.state.param(studio_plugin::ParamId(reverse)),
        Some(1.0)
    );
    let params = read(&mut session);
    assert_eq!(params.iter().find(|p| p.id == reverse).unwrap().value, 1.0);
    assert_eq!(session.history.undo_len(), 2);
    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert!(matches!(
        session.project().channel(channel).unwrap().kind,
        studio_core::ChannelKind::Sampler { root_key: 48, .. }
    ));
}

#[test]
fn new_discards_only_when_asked_and_undo_clears_dirty() {
    let mut session = session();
    let tempo = |session: &mut Session, bpm| {
        session
            .handle(RequestPayload::Command(Command::SetTempo { bpm }))
            .unwrap()
    };
    tempo(&mut session, 100.0);
    tempo(&mut session, 110.0);
    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert!(session.is_dirty());
    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert!(!session.is_dirty());
    session
        .handle(RequestPayload::Session(SessionCommand::Redo))
        .unwrap();
    assert!(session.is_dirty());

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    session
        .handle(RequestPayload::Session(SessionCommand::Save {
            path: Some(path),
        }))
        .unwrap();
    tempo(&mut session, 120.0);
    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert!(!session.is_dirty());
    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert!(session.is_dirty());

    session
        .handle(RequestPayload::Session(SessionCommand::New {
            name: Some("Fresh".into()),
            discard_unsaved: true,
        }))
        .unwrap();
    assert_eq!(session.project().meta.name, "Fresh");
    assert!(!session.is_dirty());
}

#[test]
fn save_rename_star_and_delete_a_user_preset() {
    studio_utils::paths::isolate_config_dir();
    let mut session = session();
    let Ok(Response::ChannelAdded { channel, .. }) =
        session.handle(RequestPayload::Command(Command::AddInstrumentChannel {
            processor: studio_plugin::builtin::FM_ID.into(),
            name: None,
            mixer_track: None,
            preset: None,
        }))
    else {
        panic!("no channel");
    };
    let owner = ProcessorOwner::Channel { channel };
    let saved = session
        .handle(RequestPayload::Session(SessionCommand::SavePreset {
            owner,
            name: "Session Bell".into(),
            tags: vec!["Bell".into()],
        }))
        .unwrap();
    let Response::PresetSaved { name, path } = saved else {
        panic!("unexpected {saved:?}");
    };
    assert_eq!(name, "Session Bell");
    assert_eq!(studio_project::load_preset(&path).unwrap().tags, ["bell"]);
    let edit = |session: &mut Session, preset: PresetSpec, change| {
        session.handle(RequestPayload::Session(SessionCommand::EditPreset {
            preset,
            change,
        }))
    };
    let file = |path: &std::path::Path| PresetSpec::File {
        path: path.to_path_buf(),
    };
    edit(
        &mut session,
        file(&path),
        PresetChange::Favourite { favourite: true },
    )
    .unwrap();
    let Ok(Response::PresetSaved { path: renamed, .. }) = edit(
        &mut session,
        file(&path),
        PresetChange::Rename {
            name: "Session Bell 2".into(),
        },
    ) else {
        panic!("no rename");
    };
    let fm = studio_plugin::ProcessorId::new(studio_plugin::builtin::FM_ID);
    let entry = studio_project::list_presets(&fm)
        .into_iter()
        .find(|entry| entry.name == "Session Bell 2")
        .unwrap();
    assert!(entry.favourite);
    let factory = PresetSpec::Factory {
        id: "Instruments/Synth/Clean Sine Sub".into(),
    };
    assert!(edit(&mut session, factory.clone(), PresetChange::Delete).is_err());
    edit(
        &mut session,
        factory,
        PresetChange::Favourite { favourite: false },
    )
    .unwrap();
    edit(&mut session, file(&renamed), PresetChange::Delete).unwrap();
    assert!(!renamed.exists());
}
