#![allow(clippy::panic, reason = "test")]

use studio_core::{MixerTrackIndex, Project, Tick};

use super::*;
use crate::command::{ChannelSetting, Command, MixerSetting, NoteSpec, WriteMode};
use crate::test_support::run;
use crate::view::Response;

fn snapshot(project: &Project) -> crate::view::Snapshot {
    match query(project, Query::Snapshot).unwrap() {
        Response::Snapshot(snapshot) => snapshot,
        other => panic!("unexpected {other:?}"),
    }
}

#[test]
fn default_project_shows_only_master() {
    let snapshot = snapshot(&Project::new_default());
    assert_eq!(snapshot.mixer.len(), 1);
    assert_eq!(snapshot.info.ppq, studio_core::PPQ);
    assert_eq!(snapshot.info.ticks_per_bar, Tick(384));
    assert_eq!(snapshot.channels.len(), 4);
}

#[test]
fn used_inserts_appear() {
    let mut project = Project::new_default();
    let channel = project.channels[0].id;
    run(
        &mut project,
        Command::SetChannel {
            channel,
            setting: ChannelSetting::MixerTrack(MixerTrackIndex(2)),
        },
    );
    run(
        &mut project,
        Command::SetMixerTrack {
            track: MixerTrackIndex(5),
            setting: MixerSetting::Pan(-0.5),
        },
    );
    let indices: Vec<u16> = snapshot(&project).mixer.iter().map(|m| m.index.0).collect();
    assert_eq!(indices, [0, 2, 5]);
}

#[test]
fn step_lanes_render_as_a_grid() {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let kick = project.channels[0].id;
    let clap = project.channels[1].id;
    run(
        &mut project,
        Command::SetSteps {
            pattern,
            channel: kick,
            steps: [true, false, false, false].repeat(4),
            velocity: None,
        },
    );
    run(
        &mut project,
        Command::WriteNotes {
            pattern,
            channel: clap,
            notes: vec![NoteSpec {
                start: Tick(0),
                length: Tick(96),
                key: 62,
                velocity: None,
                pan: None,
                ..Default::default()
            }],
            mode: WriteMode::Add,
        },
    );
    let snapshot = snapshot(&project);
    let lanes = &snapshot.patterns[0].lanes;
    assert_eq!(lanes[0].steps.as_deref(), Some("x...x...x...x..."));
    assert_eq!(lanes[1].steps, None);
    assert_eq!(lanes[1].key_range, Some((62, 62)));
}
