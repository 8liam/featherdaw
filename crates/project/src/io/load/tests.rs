use std::path::PathBuf;
use std::time::{Duration, Instant};

use studio_core::{Bpm, Note, Pattern, PatternLane, Project, SampleRef, Tick};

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
            .contains("\n  \"format_version\": 1")
    );
}

#[test]
fn versions_are_checked_before_current_schema() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.osp");
    fs::write(&path, br#"{"format_version": 2, "next_id": "future"}"#).unwrap();
    assert!(matches!(
        load_project(&path),
        Err(ProjectError::NewerFormat {
            found: 2,
            supported: 1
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
fn release_save_and_load_1000_patterns_under_50ms_each() {
    if cfg!(debug_assertions) {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("large.osp");
    let mut project = Project::new_default();
    project.patterns.clear();
    let channel = project.channels[0].id;
    for index in 0..1000 {
        let mut pattern = Pattern::numbered(project.allocate_pattern_id(), index + 1);
        let notes = (0..10)
            .map(|step| Note {
                id: project.allocate_note_id(),
                start: Tick(step * 24),
                length: Tick(24),
                key: 60,
                velocity: 1.0,
                pan: 0.0,
                muted: false,
            })
            .collect();
        pattern.lanes.push(PatternLane { channel, notes });
        project.patterns.push(pattern);
    }
    let start = Instant::now();
    save_project(&project, &path).unwrap();
    let save = start.elapsed();
    let start = Instant::now();
    let loaded = load_project(&path).unwrap();
    let load = start.elapsed();
    println!("1,000 patterns and 10,000 notes: save {save:?}, load {load:?}");
    assert_eq!(loaded.project, project);
    assert!(save < Duration::from_millis(50), "save took {save:?}");
    assert!(load < Duration::from_millis(50), "load took {load:?}");
}
