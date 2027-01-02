#![allow(clippy::panic, reason = "test")]

use std::path::PathBuf;
use std::sync::Arc;

use studio_library::{LibraryConfig, LibraryFolder, LibraryFolderId};
use studio_plugin::Registry;

use super::*;
use crate::catalog::CatalogQuery;
use crate::command::{Command, PresetChange, PresetSpec};
use crate::error::{ControlError, Invalid};
use crate::library::{Library, LibraryQuery};
use crate::model::{PanelSpec, ProcessorKindSpec, ProcessorOwner};
use crate::protocol::RequestPayload;
use crate::protocol::config::PROTOCOL_VERSION;
use crate::test_support::{RATE, write_flp, write_wav};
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
            ..Default::default()
        },
        crate::NoteSpec {
            start: studio_core::Tick(192),
            length: studio_core::Tick(48),
            key: 67,
            velocity: Some(1.0),
            ..Default::default()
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

/// A pitch request on `clip` or `source` with no edits.
fn pitch(op: PitchOpSpec, clip: Option<studio_core::ClipId>, source: Option<PathBuf>) -> PitchSpec {
    PitchSpec {
        op,
        clip,
        source,
        root: None,
        scale: None,
        correction: None,
        transition_ms: None,
        edits: Vec::new(),
        dir: None,
        channel: None,
        name: None,
    }
}

fn edit_pitch(session: &mut Session, spec: PitchSpec) -> Result<Response, ControlError> {
    session.handle(RequestPayload::Session(SessionCommand::EditPitch { spec }))
}

#[test]
fn pitch_edits_render_beside_the_source_and_swap_one_clip() {
    let dir = tempfile::tempdir().unwrap();
    // A4 for one second, so 192 ticks at 120 BPM.
    let wav = write_wav(dir.path(), "vox.wav", RATE);
    let bytes = std::fs::read(&wav).unwrap();
    let mut session = session();
    let track = session.project().playlist.tracks[0].id;
    let placed = session.handle(RequestPayload::Command(Command::PlaceAudioClip {
        track,
        sample: wav.clone(),
        start: studio_core::Tick(0),
        length: None,
        mixer_track: None,
    }));
    let Ok(Response::AudioClipPlaced { clip, channel, .. }) = placed else {
        panic!("{placed:?}");
    };
    let before = session.project().clone();
    let steps = session.history.undo_len();

    let found = edit_pitch(&mut session, pitch(PitchOpSpec::Detect, Some(clip), None)).unwrap();
    let Response::Pitch { notes, source, .. } = found else {
        panic!("{found:?}");
    };
    assert_eq!((notes.len(), source), (1, wav.clone()));
    assert!((notes[0].sung - 69.0).abs() < 0.02, "{notes:?}");
    assert_eq!(session.history.undo_len(), steps);

    let out = dir.path().join("Rendered");
    let mut spec = pitch(PitchOpSpec::Render, Some(clip), None);
    assert!(matches!(
        edit_pitch(&mut session, spec.clone()),
        Err(ControlError::NoRenderDir)
    ));
    spec.dir = Some(out.clone());
    let refused = edit_pitch(&mut session, spec.clone()).unwrap_err();
    assert!(
        matches!(refused, ControlError::Invalid(Invalid::NoPitchEdits)),
        "{refused}"
    );
    spec.edits = vec![
        PitchEditSpec {
            note: Some(0),
            key: Some(72.0),
            split_at: Some(0.5),
            ..Default::default()
        },
        PitchEditSpec {
            note: Some(1),
            semitones: Some(-2.0),
            ..Default::default()
        },
    ];
    let done = edit_pitch(&mut session, spec.clone()).unwrap();
    let Response::Pitch {
        notes,
        path: Some(path),
        channel: played,
        ..
    } = done
    else {
        panic!("{done:?}");
    };
    assert_eq!(path, out.join("vox tuned.wav"));
    assert_eq!(played, Some(channel));
    let pitches: Vec<i32> = notes.iter().map(|n| n.pitch.round() as i32).collect();
    assert_eq!(pitches, [72, 67]);
    assert_eq!(std::fs::read(&wav).unwrap(), bytes);
    let (_, file) = studio_core::clip_file(session.project(), clip).unwrap();
    assert_eq!(file, path);
    // The render sings what was asked.
    let rendered = pitch(PitchOpSpec::Detect, None, Some(path));
    let heard = edit_pitch(&mut session, rendered).unwrap();
    let Response::Pitch { notes, .. } = heard else {
        panic!("{heard:?}");
    };
    let sung: Vec<i32> = notes.iter().map(|n| n.sung.round() as i32).collect();
    assert_eq!(sung, [72, 67]);
    // The clip keeps its edits and the recording they belong to.
    let saved = edit_pitch(&mut session, pitch(PitchOpSpec::Detect, Some(clip), None)).unwrap();
    let Response::Pitch { notes, source, .. } = saved else {
        panic!("{saved:?}");
    };
    let of = |value: fn(&crate::PitchNoteView) -> f64| {
        let values = notes.iter().map(value);
        values.map(|value| value.round() as i32).collect::<Vec<_>>()
    };
    assert_eq!((source, of(|n| n.sung)), (wav.clone(), vec![69, 69]));
    assert_eq!(of(|n| n.pitch), [72, 67]);
    // Taking them all back is a render too.
    let mut clean = pitch(PitchOpSpec::Render, Some(clip), None);
    clean.dir = Some(out.clone());
    clean.edits = vec![PitchEditSpec {
        reset: true,
        ..Default::default()
    }];
    edit_pitch(&mut session, clean).unwrap();
    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();

    session
        .handle(RequestPayload::Session(SessionCommand::Undo))
        .unwrap();
    assert_eq!(session.project().playlist, before.playlist);
    assert_eq!(session.project().channels, before.channels);

    // A second render never replaces the first.
    let again = edit_pitch(&mut session, spec).unwrap();
    assert!(
        matches!(&again, Response::Pitch { path: Some(p), .. } if p.ends_with("vox tuned 3.wav")),
        "{again:?}"
    );
}

#[test]
fn sung_notes_become_a_pattern() {
    let dir = tempfile::tempdir().unwrap();
    let wav = write_wav(dir.path(), "vox.wav", RATE);
    let mut session = session();
    session
        .handle(RequestPayload::Command(Command::SetTempo { bpm: 120.0 }))
        .unwrap();
    let mut spec = pitch(PitchOpSpec::ToMidi, None, Some(wav));
    spec.edits = vec![PitchEditSpec {
        semitones: Some(3.0),
        ..Default::default()
    }];
    let made = edit_pitch(&mut session, spec).unwrap();
    let Response::Pitch {
        pattern: Some(pattern),
        channel: Some(channel),
        midi_notes: Some(1),
        path: None,
        ..
    } = made
    else {
        panic!("{made:?}");
    };
    let pattern = session.project().pattern(pattern).unwrap();
    assert_eq!(pattern.name, "vox");
    let note = &pattern.lane(channel).unwrap().notes[0];
    assert_eq!(note.key, 72);
    assert!((186..=192).contains(&note.length.0), "{note:?}");
}

#[test]
fn bad_pitch_requests_name_the_edit_and_change_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let wav = write_wav(dir.path(), "vox.wav", RATE / 2);
    let mut session = session();
    let before = session.project().clone();
    let bad = [
        PitchEditSpec {
            note: Some(4),
            ..Default::default()
        },
        PitchEditSpec {
            join: true,
            ..Default::default()
        },
        PitchEditSpec {
            note: Some(0),
            key: Some(60.0),
            semitones: Some(1.0),
            ..Default::default()
        },
        PitchEditSpec {
            formant: Some(40.0),
            ..Default::default()
        },
    ];
    for edit in bad {
        let mut spec = pitch(PitchOpSpec::Render, None, Some(wav.clone()));
        spec.dir = Some(dir.path().join("out"));
        spec.edits = vec![PitchEditSpec::default(), edit];
        let error = edit_pitch(&mut session, spec).unwrap_err();
        assert!(error.to_string().starts_with("edits[1]: "), "{error}");
        assert_eq!(error.code(), crate::protocol::ErrorCode::InvalidArgument);
    }
    let missing = pitch(PitchOpSpec::Detect, Some(studio_core::ClipId(9_999)), None);
    let error = edit_pitch(&mut session, missing).unwrap_err();
    assert_eq!(error.code(), crate::protocol::ErrorCode::NotFound);
    let both = pitch(PitchOpSpec::Detect, None, None);
    assert!(edit_pitch(&mut session, both).is_err());
    assert_eq!(session.project(), &before);
    assert!(!dir.path().join("out").exists());
}

#[test]
fn a_batch_of_param_changes_is_checked_like_single_ones() {
    let dir = tempfile::tempdir().unwrap();
    let kick = write_wav(dir.path(), "kick.wav", 480);
    let mut session = session();
    let added = session
        .handle(RequestPayload::Command(Command::AddSamplerChannel {
            name: None,
            sample: kick.clone(),
            mixer_track: None,
            root_key: None,
        }))
        .unwrap();
    let Response::ChannelAdded { channel, .. } = added else {
        panic!("unexpected {added:?}");
    };
    let owner = ProcessorOwner::Channel { channel };
    let set = |param, value| Command::SetProcessorParam {
        owner,
        param,
        value: Some(value),
    };
    let batch = |commands| RequestPayload::Batch {
        label: None,
        commands,
    };
    // Without the file there is nothing to set, and nothing is remembered.
    let away = dir.path().join("away.wav");
    std::fs::rename(&kick, &away).unwrap();
    assert!(matches!(
        session.handle(RequestPayload::Command(set(10, 1.0))),
        Err(ControlError::UnknownProcessor(_))
    ));
    std::fs::rename(&away, &kick).unwrap();
    session
        .handle(batch(vec![set(10, 1.0), set(9, 1.0), set(10, 0.0)]))
        .unwrap();
    let state = |session: &Session| {
        let config = session.project().processor(owner.into()).unwrap();
        config.state.clone()
    };
    let before = state(&session);
    assert_eq!(before.param(studio_plugin::ParamId(9)), Some(1.0));
    assert_eq!(before.param(studio_plugin::ParamId(10)), Some(0.0));
    for _ in 0..2 {
        assert!(matches!(
            session.handle(batch(vec![set(9, 0.0), set(10, 2.0)])),
            Err(ControlError::Invalid(Invalid::ParamValue { param: 10, .. }))
        ));
        assert!(matches!(
            session.handle(batch(vec![set(9, 0.0), set(999, 0.0)])),
            Err(ControlError::UnknownParam { param: 999, .. })
        ));
    }
    assert_eq!(state(&session), before);
}
