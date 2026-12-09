use std::path::PathBuf;

use studio_core::{Bpm, Note, PatternLane, Project, SampleRef, Tick};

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
    assert!(
        fs::read_to_string(path)
            .unwrap()
            .contains("\n  \"format_version\": 2")
    );
}

#[test]
fn versions_are_checked_before_current_schema() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    fs::write(&path, br#"{"format_version": 3, "next_id": "future"}"#).unwrap();
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::NewerFormat {
            found: 3,
            supported: 2
        })
    ));
    fs::write(&path, br#"{"format_version": 0}"#).unwrap();
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::UnsupportedFormat(0))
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
