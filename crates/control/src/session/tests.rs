#![allow(clippy::panic, reason = "test")]

use std::sync::Arc;

use studio_library::{LibraryConfig, LibraryFolder, LibraryFolderId};
use studio_plugin::Registry;

use super::*;
use crate::catalog::CatalogQuery;
use crate::command::Command;
use crate::error::ControlError;
use crate::library::{Library, LibraryQuery};
use crate::model::{PanelSpec, ProcessorKindSpec, ProcessorOwner};
use crate::protocol::RequestPayload;
use crate::protocol::config::PROTOCOL_VERSION;
use crate::test_support::write_wav;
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
        },
        LiveCommand::EditPattern {
            pattern: studio_core::PatternId(1),
            alternate: false,
        },
        LiveCommand::SetEditPatternsIn {
            editor: crate::PatternEditorSpec::ChannelRack,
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
    let new = session.handle(RequestPayload::Session(SessionCommand::New { name: None }));
    assert!(matches!(new, Err(ControlError::Unsaved)));
    let open = session.handle(RequestPayload::Session(SessionCommand::Open {
        path: "/nowhere/song.osp".into(),
    }));
    let error = open.unwrap_err();
    assert_eq!(error.code(), crate::ErrorCode::Unavailable);
    assert_eq!(session.project().tempo.0, 100.0);
}
