use std::path::PathBuf;

use studio_core::{
    Bpm, Channel, ChannelKind, Clip, ClipId, ClipSource, CurvePoint, Glide, Note, NoteColor,
    NoteCurves, NoteExpression, PatternLane, Project, SampleRef, Tick,
};

use super::*;
use crate::{resolve_missing_samples, save_project};

fn write_invalid(path: &Path, edit: impl FnOnce(&mut Project)) {
    let mut project = Project::new_default();
    edit(&mut project);
    save_project(&project, path).unwrap();
}

#[test]
fn project_round_trips_and_save_removes_the_temp_file() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let project = Project::new_default();
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);
    assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    assert!(fs::read_to_string(path).unwrap().contains(&format!(
        "\n  \"format_version\": {}",
        studio_core::PROJECT_FORMAT_VERSION
    )));
}

#[test]
fn mixer_stereo_tools_and_slot_names_round_trip_and_separation_is_checked() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("stereo.osp");
    let mut project = Project::new_default();
    let track = &mut project.mixer.tracks[1];
    track.phase_inverted = true;
    track.swap_stereo = true;
    track.stereo_separation = -0.5;
    track.effects_bypassed = true;
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);

    write_invalid(&path, |project| {
        project.mixer.tracks[1].stereo_separation = 1.5;
    });
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::InvalidProject(_))
    ));
}

#[test]
fn files_without_project_info_load_and_info_round_trips() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    project.meta.author = "Someone".into();
    save_project(&project, &path).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("\"info\""), "empty info is not written");
    let loaded = load_project(&path).unwrap().project;
    assert_eq!(loaded.meta.info, studio_core::ProjectInfo::default());
    assert_eq!(loaded.meta.author, "Someone");

    project.meta.info = studio_core::ProjectInfo {
        title: "Night drive".into(),
        genre: "Synthwave".into(),
        text: "Second draft.".into(),
    };
    save_project(&project, &path).unwrap();
    assert_eq!(
        load_project(&path).unwrap().project.meta.info,
        project.meta.info
    );
}

#[test]
fn markers_loop_region_and_track_mode_round_trip_and_stay_optional() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    save_project(&project, &path).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    for key in ["\"markers\"", "\"loop_region\"", "\"mode\""] {
        assert!(!saved.contains(key), "{key} is written when unused");
    }
    let id = project.allocate_marker_id();
    project.playlist.markers.push(studio_core::TimeMarker {
        id,
        at: Tick(384),
        name: "Drop".into(),
        action: studio_core::MarkerAction::Pause,
        signature: Some(studio_core::TimeSignature {
            numerator: 5,
            denominator: 4,
        }),
    });
    project.playlist.loop_region = studio_core::LoopRegion::between(Tick(0), Tick(768));
    project.playlist.tracks[0].mode = studio_core::TrackMode::Audio;
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);

    write_invalid(&path, |project| {
        project.playlist.loop_region = Some(studio_core::LoopRegion {
            start: Tick(96),
            end: Tick(96),
        });
    });
    assert!(load_project(&path).is_err());
}

#[test]
fn versions_are_checked_before_current_schema() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let newer = studio_core::PROJECT_FORMAT_VERSION + 1;
    let future = format!(r#"{{"format_version": {newer}, "next_id": "future"}}"#);
    fs::write(&path, future).unwrap();
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::NewerFormat { found, supported })
            if found == newer && supported == studio_core::PROJECT_FORMAT_VERSION
    ));
    fs::write(&path, br#"{"format_version": 0}"#).unwrap();
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::UnsupportedFormat(0))
    ));
}

#[test]
fn a_newer_file_that_reads_as_the_current_layout_is_still_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    project.format_version = studio_core::PROJECT_FORMAT_VERSION + 1;
    save_project(&project, &path).unwrap();
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::NewerFormat { found, .. }) if found == project.format_version
    ));
    let current = r#"{"format_version": CURRENT, "next_id": "broken"}"#
        .replace("CURRENT", &studio_core::PROJECT_FORMAT_VERSION.to_string());
    fs::write(&path, current).unwrap();
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::Json { .. })
    ));
}

#[test]
fn validates_tempo_pan_gain_and_note_values() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    write_invalid(&path, |project| project.tempo = Bpm(700.0));
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::InvalidProject("tempo is out of range"))
    ));
    write_invalid(&path, |project| project.channels[0].pan = -1.1);
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::InvalidProject(_))
    ));
    write_invalid(&path, |project| project.mixer.tracks[0].volume = 20.0);
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::InvalidProject(_))
    ));
    for (key, velocity) in [(128, 0.5), (45, 1.1)] {
        write_invalid(&path, |project| {
            let note = Note {
                id: project.allocate_note_id(),
                start: Tick::ZERO,
                length: Tick(24),
                key,
                velocity,
                pan: 0.0,
                muted: false,
                expr: Default::default(),
            };
            project.patterns[0].lanes.push(PatternLane {
                channel: project.channels[0].id,
                notes: vec![note],
            });
        });
        assert!(matches!(
            load_project(&path),
            Err(ProjectError::InvalidProject(_))
        ));
    }
}

#[test]
fn resolves_relative_paths_and_then_searches_roots_in_order() {
    let dir = tempfile::tempdir().unwrap();
    let old = dir.path().join("old");
    let moved = dir.path().join("moved");
    fs::create_dir_all(old.join("projects")).unwrap();
    fs::create_dir_all(old.join("samples")).unwrap();
    fs::write(old.join("samples/hat.wav"), []).unwrap();
    let mut project = Project::new_default();
    let id = project.allocate_sample_id();
    project.samples.push(SampleRef {
        id,
        path: old.join("samples/hat.wav"),
        relative_path: None,
    });
    save_project(&project, &old.join("projects/song.osp")).unwrap();
    fs::rename(&old, &moved).unwrap();

    let path = moved.join("projects/song.osp");
    let loaded = load_project(&path).unwrap();
    assert!(loaded.missing_samples.is_empty());
    assert!(
        fs::read_to_string(&path)
            .unwrap()
            .contains("../samples/hat.wav")
    );
    let sample = &loaded.project.samples[0];
    assert_eq!(
        sample.relative_path,
        Some(PathBuf::from("../samples/hat.wav"))
    );
    assert_eq!(
        sample.path.canonicalize().unwrap(),
        moved.join("samples/hat.wav").canonicalize().unwrap()
    );

    let library = dir.path().join("library");
    let fallback = dir.path().join("other_library");
    fs::create_dir_all(library.join("nested")).unwrap();
    fs::create_dir_all(&fallback).unwrap();
    fs::write(fallback.join("hat.wav"), []).unwrap();
    fs::rename(
        moved.join("samples/hat.wav"),
        library.join("nested/hat.wav"),
    )
    .unwrap();
    let mut loaded = load_project(&path).unwrap();
    assert_eq!(loaded.missing_samples, vec![id]);
    assert!(resolve_missing_samples(&mut loaded.project, &[library.clone(), fallback]).is_empty());
    assert_eq!(
        loaded.project.samples[0].path,
        library.join("nested/hat.wav")
    );
}

#[test]
fn searches_by_the_relative_filename_when_the_absolute_path_is_foreign() {
    let dir = tempfile::tempdir().unwrap();
    let sample_path = dir.path().join("hat.wav");
    fs::write(&sample_path, []).unwrap();
    let mut project = Project::new_default();
    let id = project.allocate_sample_id();
    project.samples.push(SampleRef {
        id,
        path: PathBuf::from(r"Z:\Samples\hat.wav"),
        relative_path: Some("samples/hat.wav".into()),
    });

    assert!(resolve_missing_samples(&mut project, &[dir.path().into()]).is_empty());
    assert_eq!(project.samples[0].path, sample_path);
}

#[test]
fn saves_pack_references_and_reopens_them_from_the_installed_root() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    let id = project.allocate_sample_id();
    let sample = packs::root().unwrap().join("Drums/Kicks/Kick - Deep.wav");
    project.samples.push(SampleRef {
        id,
        path: sample.clone(),
        relative_path: None,
    });

    save_project(&project, &path).unwrap();
    let saved: Project = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        saved.samples[0].path,
        Path::new("pack:/Drums/Kicks/Kick - Deep.wav")
    );
    assert!(saved.samples[0].relative_path.is_none());

    let loaded = load_project(&path).unwrap();
    assert!(loaded.missing_samples.is_empty());
    assert_eq!(
        loaded.project.samples[0].path,
        sample.canonicalize().unwrap()
    );
}

#[test]
fn a_missing_pack_reference_survives_save_and_skips_user_search_roots() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    let id = project.allocate_sample_id();
    let reference = PathBuf::from("pack:/Missing/kick.wav");
    project.samples.push(SampleRef {
        id,
        path: reference.clone(),
        relative_path: None,
    });
    fs::write(dir.path().join("kick.wav"), []).unwrap();

    save_project(&project, &path).unwrap();
    let mut loaded = load_project(&path).unwrap();
    loaded
        .resolve_samples(&path, &[dir.path().to_owned()])
        .unwrap();
    assert_eq!(loaded.missing_samples, vec![id]);
    assert_eq!(loaded.project.samples[0].path, reference);
}

/// A project saved by 0.1.0-alpha.1, before instruments and effects.
const ALPHA_1_PROJECT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/alpha1-screens.osp"
);

#[test]
fn alpha_1_projects_migrate_and_round_trip() {
    let loaded = load_project(Path::new(ALPHA_1_PROJECT)).unwrap();
    let project = loaded.project;
    assert_eq!(project.format_version, studio_core::PROJECT_FORMAT_VERSION);
    assert!(!project.channels.is_empty());
    assert!(!project.playlist.clips.is_empty());
    assert!(
        project
            .mixer
            .tracks
            .iter()
            .all(|track| track.effects.is_empty())
    );
    assert_eq!(project.processors().count(), 0);

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("migrated.osp");
    save_project(&project, &path).unwrap();
    let again = load_project(&path).unwrap().project;
    assert_eq!(again.channels, project.channels);
    assert_eq!(again.patterns, project.patterns);
    assert_eq!(again.playlist, project.playlist);
    assert_eq!(again.mixer, project.mixer);
}

#[test]
fn instruments_and_effects_survive_a_save_even_when_unknown() {
    use studio_core::{Channel, EffectSlot, MixerTrackIndex};
    use studio_plugin::{ParamId, ProcessorConfig, ProcessorId, StateBlob};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    let mut missing = ProcessorConfig::new(ProcessorId::new("clap:com.example.missing"));
    missing.state.set_param(ParamId(9), Some(0.5));
    missing.state.blob = StateBlob(vec![1, 2, 3]);
    let id = project.allocate_channel_id();
    project
        .channels
        .push(Channel::instrument(id, "Hosted", missing.clone()));
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[usize::from(MixerTrackIndex(3).0)]
        .effects
        .push(EffectSlot::new(slot, missing));
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);
}

/// A version 2 project with an instrument channel and a mixer effect,
/// written before automation existed.
const VERSION_2_PROJECT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/v2-instrument-effect.osp"
);

#[test]
fn version_2_projects_migrate_and_round_trip() {
    use studio_plugin::ParamId;

    let project = load_project(Path::new(VERSION_2_PROJECT)).unwrap().project;
    assert_eq!(project.format_version, studio_core::PROJECT_FORMAT_VERSION);
    assert!(project.automation.is_empty());
    assert_eq!(project.processors().count(), 2);
    let synth = project
        .channels
        .iter()
        .find_map(studio_core::Channel::processor)
        .unwrap();
    assert_eq!(synth.state.param(ParamId(5)), Some(1200.0));

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("migrated.osp");
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);
}

#[test]
fn automation_clips_round_trip() {
    use studio_core::{
        Automation, AutomationPoint, AutomationTarget, ChannelAutomation, Clip, ClipSource,
        CurveShape, ProcessorKey,
    };

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    let targets = [
        AutomationTarget::Channel {
            channel,
            param: ChannelAutomation::Pitch,
        },
        AutomationTarget::Processor {
            owner: ProcessorKey::Channel(channel),
            param: studio_plugin::ParamId(5),
        },
        AutomationTarget::Tempo,
    ];
    for (index, target) in targets.into_iter().enumerate() {
        let id = project.allocate_automation_id();
        let mut automation = Automation::flat(id, "Envelope", target, 0.25, Tick(192));
        automation.points.insert(
            1,
            AutomationPoint {
                time: Tick(96),
                value: 0.9,
                shape: CurveShape::Stairs,
                tension: -0.4,
            },
        );
        project.automation.push(automation);
        let clip = Clip {
            id: project.allocate_clip_id(),
            track: project.playlist.tracks[index].id,
            start: Tick(48),
            length: Tick(192),
            source: ClipSource::Automation {
                automation: id,
                offset: Tick(24),
            },
            muted: false,
        };
        project.playlist.clips.push(clip);
    }
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);

    // A clip whose envelope is gone is rejected.
    project.automation.pop();
    save_project(&project, &path).unwrap();
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::InvalidProject(_))
    ));
}

/// The version 3 demo song, written before mixer sends existed.
const VERSION_3_PROJECT: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/v3-night-drive.osp"
);

#[test]
fn version_3_projects_migrate_and_round_trip() {
    let bytes = fs::read(VERSION_3_PROJECT).unwrap();
    let header: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(header["format_version"], 3);

    let project = load_project(Path::new(VERSION_3_PROJECT)).unwrap().project;
    assert_eq!(project.format_version, studio_core::PROJECT_FORMAT_VERSION);
    assert!(!project.automation.is_empty());
    assert!(
        project
            .mixer
            .tracks
            .iter()
            .all(|track| track.sends.is_empty())
    );

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("migrated.osp");
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);
}

#[test]
fn bad_sends_and_routing_loops_are_repaired_on_load() {
    use studio_core::{MixerSend, MixerTrackIndex};

    let send = |to: u16, level: f32| MixerSend::audio(MixerTrackIndex(to), level);
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    write_invalid(&path, |project| {
        let tracks = &mut project.mixer.tracks;
        tracks[0].sends = vec![send(1, 1.0)];
        tracks[1].sends = vec![send(3, 9.0), send(1, 1.0), send(2, 0.5), send(2, 0.7)];
        tracks[2].route_to = MixerTrackIndex(4);
        tracks[4].sends = vec![send(2, 1.0)];
        tracks[5].route_to = MixerTrackIndex(5);
    });
    let project = load_project(&path).unwrap().project;
    let tracks = &project.mixer.tracks;
    assert!(tracks[0].sends.is_empty());
    assert_eq!(tracks[1].sends, [send(2, 0.5), send(3, 2.0)]);
    assert_eq!(tracks[5].route_to, MixerTrackIndex::MASTER);
    assert!(tracks[2].route_to != MixerTrackIndex(4) || tracks[4].sends.is_empty());
    assert_eq!(project.mixer.check_routing(), Ok(()));
}

#[test]
fn sidechain_sends_and_peak_controllers_round_trip_and_stay_optional() {
    use studio_core::{
        AutomationTarget, Controller, MixerAutomation, MixerSend, MixerTrackIndex, TargetLink,
    };

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    project.mixer.tracks[1]
        .sends
        .push(MixerSend::audio(MixerTrackIndex(3), 0.5));
    save_project(&project, &path).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    for key in ["\"sidechain\"", "\"controllers\""] {
        assert!(!saved.contains(key), "{key} is written when unused");
    }
    assert_eq!(load_project(&path).unwrap().project, project);

    project.mixer.tracks[1].sends[0].sidechain = true;
    let id = project.allocate_controller_id();
    let mut controller = Controller::peak(id, "Peak", MixerTrackIndex(1));
    if let Some(peak) = controller.as_peak_mut() {
        peak.volume = -0.5;
    }
    controller
        .targets
        .push(TargetLink::full(AutomationTarget::MixerTrack {
            track: MixerTrackIndex(3),
            param: MixerAutomation::Volume,
        }));
    project.controllers.push(controller);
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);

    // A file saved before controllers had kinds and links had ranges.
    let mut value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    value["controllers"] = serde_json::json!([{
        "id": id.0, "name": "Peak", "source": 1, "base": 0.0, "volume": -0.5,
        "tension": 0.0, "attack_ms": 5.0, "release_ms": 150.0,
        "targets": [{"MixerTrack": {"track": 3, "param": "Volume"}}]
    }]);
    fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);

    let broken = |change: fn(&mut studio_core::PeakSettings)| {
        move |project: &mut Project| {
            let id = project.allocate_controller_id();
            let mut controller = Controller::peak(id, "Peak", MixerTrackIndex(1));
            if let Some(peak) = controller.as_peak_mut() {
                change(peak);
            }
            project.controllers.push(controller);
        }
    };
    write_invalid(&path, broken(|c| c.source = MixerTrackIndex(999)));
    assert!(load_project(&path).is_err());
    write_invalid(&path, broken(|c| c.base = 2.0));
    assert!(load_project(&path).is_err());
    write_invalid(&path, broken(|c| c.lfo.speed_hz = -1.0));
    assert!(load_project(&path).is_err());
}

fn with_note(project: &mut Project, expr: NoteExpression) {
    let note = Note {
        id: project.allocate_note_id(),
        start: Tick::ZERO,
        length: Tick(24),
        key: 60,
        velocity: 0.8,
        pan: 0.0,
        muted: false,
        expr,
    };
    project.patterns[0].lanes.push(PatternLane {
        channel: project.channels[0].id,
        notes: vec![note],
    });
}

fn points(values: &[(u64, f32)]) -> Vec<CurvePoint> {
    values
        .iter()
        .map(|&(at, value)| CurvePoint {
            at: Tick(at),
            value,
        })
        .collect()
}

#[test]
fn a_project_without_expression_or_mpe_saves_as_before() {
    let mut project = Project::new_default();
    with_note(&mut project, NoteExpression::default());
    let json = serde_json::to_string(&project).unwrap();
    assert!(!json.contains("curves") && !json.contains("mpe"));
    let back: Project = serde_json::from_str(&json).unwrap();
    assert_eq!(back, project);
}

#[test]
fn note_expression_survives_save_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("glide.osp");
    let mut project = Project::new_default();
    with_note(
        &mut project,
        NoteExpression {
            release: 0.2,
            mod_x: 0.1,
            mod_y: 0.9,
            glide: Glide::Slide,
            color: NoteColor::new(3),
            fine_pitch: 42.0,
            group: Some(1),
            accent: true,
            curves: NoteCurves {
                bend: points(&[(0, 0.0), (10, 2.5)]),
                ..NoteCurves::default()
            }
            .shared(),
        },
    );
    project.mpe.bend_range = 24;
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);
}

#[test]
fn out_of_range_note_expression_is_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("bad.osp");
    let base = NoteExpression::default();
    for expr in [
        NoteExpression {
            release: 1.5,
            ..base.clone()
        },
        NoteExpression {
            mod_y: -0.5,
            ..base.clone()
        },
        NoteExpression {
            color: NoteColor(studio_core::NOTE_COLOR_GROUPS),
            ..base.clone()
        },
        NoteExpression {
            fine_pitch: studio_core::NOTE_FINE_PITCH_MAX + 1.0,
            ..base.clone()
        },
        NoteExpression {
            curves: NoteCurves {
                pressure: points(&[(0, 1.5)]),
                ..NoteCurves::default()
            }
            .shared(),
            ..base.clone()
        },
        NoteExpression {
            curves: NoteCurves {
                bend: points(&[(5, 0.0), (5, 1.0)]),
                ..NoteCurves::default()
            }
            .shared(),
            ..base.clone()
        },
    ] {
        write_invalid(&path, |project| with_note(project, expr));
        assert!(matches!(
            load_project(&path),
            Err(ProjectError::InvalidProject(_))
        ));
    }
}

#[test]
fn recording_settings_and_takes_round_trip_and_takes_are_checked() {
    use studio_core::{MonitorMode, TakeGroup, TakeSource};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("takes.osp");
    let mut project = Project::new_default();
    let track = &mut project.mixer.tracks[1];
    track.armed = true;
    track.input = Some(3);
    track.monitor = MonitorMode::Auto;
    let group = TakeGroup {
        id: project.allocate_take_group_id(),
        active: 0,
        source: TakeSource::Audio { clips: Vec::new() },
    };
    // An empty group is refused: its active take does not exist.
    project.takes.push(group.clone());
    save_project(&project, &path).unwrap();
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::InvalidProject(_))
    ));
    project.takes[0].source = TakeSource::Audio {
        clips: vec![studio_core::ClipId(1)],
    };
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);
}

fn project_with_notes(count: usize) -> Project {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    let notes = (0..count)
        .map(|index| Note {
            id: project.allocate_note_id(),
            start: Tick(index as u64 * 24),
            length: Tick(24),
            key: (index % 128) as u8,
            velocity: 0.8,
            pan: 0.0,
            muted: false,
            expr: Default::default(),
        })
        .collect();
    project.patterns[0]
        .lanes
        .push(PatternLane { channel, notes });
    project
}

/// Timing harness: `cargo test -p studio-project --release load_timing -- --ignored --nocapture`.
#[test]
#[ignore = "timing harness"]
fn load_timing() {
    const RUNS: u32 = 10;
    let dir = tempfile::tempdir().unwrap();
    for count in [100_000, 400_000] {
        let path = dir.path().join(format!("notes-{count}.osp"));
        let project = project_with_notes(count);
        save_project(&project, &path).unwrap();
        let loaded = load_project(&path).unwrap().project;
        assert_eq!(loaded, project);
        let started = std::time::Instant::now();
        for _ in 0..RUNS {
            std::hint::black_box(load_project(&path).unwrap());
        }
        let ms =
            |since: std::time::Instant| since.elapsed().as_secs_f64() * 1000.0 / f64::from(RUNS);
        let total = ms(started);
        let bytes = fs::read(&path).unwrap();
        let started = std::time::Instant::now();
        for _ in 0..RUNS {
            std::hint::black_box(serde_json::from_slice::<Header>(&bytes).unwrap());
        }
        let header = ms(started);
        let started = std::time::Instant::now();
        for _ in 0..RUNS {
            std::hint::black_box(serde_json::from_slice::<Project>(&bytes).unwrap());
        }
        let parse = ms(started);
        let mut copies: Vec<Project> = (0..RUNS).map(|_| loaded.clone()).collect();
        let started = std::time::Instant::now();
        for copy in &mut copies {
            validate::validate(copy).unwrap();
        }
        let checks = ms(started);
        println!(
            "{count} notes: load_project {total:.2} ms (header {header:.2}, parse {parse:.2}, validate {checks:.2})"
        );
    }
}

#[test]
fn launch_slots_round_trip_stay_optional_and_bad_ones_are_dropped() {
    use studio_core::{ClipSource, LaunchContent, LaunchMode, LaunchQuantize, LaunchSlot};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    save_project(&project, &path).unwrap();
    let saved = fs::read_to_string(&path).unwrap();
    assert!(
        !saved.contains("performance"),
        "an unused grid is not written"
    );
    assert_eq!(load_project(&path).unwrap().project, project);

    let pattern = ClipSource::Pattern {
        pattern: project.patterns[0].id,
        offset: Tick::ZERO,
    };
    let slot = |scene, content| LaunchSlot {
        track: project.playlist.tracks[0].id,
        scene,
        content,
        mode: LaunchMode::Gate,
        key: Some(36),
    };
    let clip = LaunchContent::Clip {
        source: pattern,
        length: Some(Tick(192)),
    };
    let good = vec![slot(0, clip), slot(1, LaunchContent::Stop)];
    let missing = LaunchContent::Clip {
        source: ClipSource::Audio {
            channel: studio_core::ChannelId(9_999),
            offset_frames: 0,
            audio: Default::default(),
        },
        length: None,
    };
    let bad = [slot(200, clip), slot(3, missing), slot(1, clip)];
    project.performance.enabled = true;
    project.performance.quantize = LaunchQuantize::TwoBars;
    project.performance.slots = good.clone();
    save_project(&project, &path).unwrap();
    assert_eq!(load_project(&path).unwrap().project, project);

    write_invalid(&path, |project| {
        project.performance.slots = [good.clone(), bad.to_vec()].concat();
    });
    assert_eq!(load_project(&path).unwrap().project.performance.slots, good);
}

#[test]
fn envelopes_of_missing_patterns_are_dropped_on_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("orphans.osp");
    let mut project = Project::new_default();
    let target = studio_core::AutomationTarget::Channel {
        channel: project.channels[0].id,
        param: studio_core::ChannelAutomation::Pan,
    };
    let owned = project.patterns[0].id;
    let missing = project.allocate_pattern_id();
    for pattern in [Some(owned), Some(missing), None] {
        let id = project.allocate_automation_id();
        project.automation.push(studio_core::Automation {
            pattern,
            ..studio_core::Automation::flat(id, "Pan", target, 0.5, Tick(96))
        });
    }
    save_project(&project, &path).unwrap();
    let loaded = load_project(&path).unwrap().project;
    let kept: Vec<_> = loaded.automation.iter().map(|a| a.pattern).collect();
    assert_eq!(kept, [Some(owned), None]);
}

#[test]
fn pitch_edits_load_and_stale_ones_are_dropped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    let mut project = Project::new_default();
    let [source, played] = ["vox.wav", "vox tuned.wav"].map(|name| {
        let id = project.allocate_sample_id();
        project.samples.push(SampleRef {
            id,
            path: dir.path().join(name),
            relative_path: None,
        });
        id
    });
    let id = project.allocate_channel_id();
    let mut channel = Channel::sampler(id, "Vox");
    channel.kind = ChannelKind::AudioClip { sample: played };
    project.channels.push(channel);
    let clip = project.allocate_clip_id();
    project.playlist.clips.push(Clip {
        id: clip,
        track: project.playlist.tracks[0].id,
        start: Tick(0),
        length: Tick(96),
        source: ClipSource::Audio {
            channel: id,
            offset_frames: 0,
            audio: Default::default(),
        },
        muted: false,
    });
    let edit = |clip, played| studio_core::PitchEdit {
        clip,
        source,
        played,
        sheet: studio_core::PitchSheet {
            frames: 48_000,
            settings: Default::default(),
            notes: vec![studio_core::PitchNote::unedited(0, 24_000, 60.0)],
        },
    };
    project.pitch_edits = vec![edit(clip, played), edit(ClipId(9_999), played)];
    crate::save_project(&project, &path).unwrap();
    let loaded = load_project(&path).unwrap().project;
    assert_eq!(loaded.pitch_edits, [edit(clip, played)]);

    // The clip plays the recording again, so notes of a render are stale.
    project.channels.last_mut().unwrap().kind = ChannelKind::AudioClip { sample: source };
    crate::save_project(&project, &path).unwrap();
    assert!(load_project(&path).unwrap().project.pitch_edits.is_empty());

    // Without edits the file has no list, as before the pitch editor.
    project.pitch_edits.clear();
    crate::save_project(&project, &path).unwrap();
    let json = fs::read_to_string(&path).unwrap();
    assert!(!json.contains("pitch_edits"));
}
