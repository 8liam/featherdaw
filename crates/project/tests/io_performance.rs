#![cfg(not(debug_assertions))]

//! Timed separately from the unit tests' writes to the same volume.

use std::time::{Duration, Instant};

use studio_core::{Note, Pattern, PatternLane, Project, Tick};
use studio_project::{load_project, save_project};

#[test]
fn release_save_and_load_1000_patterns_under_50ms_each() {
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
                expr: Default::default(),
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
