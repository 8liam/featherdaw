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

fn stats(project: &Project, drum_only: bool) -> crate::view::PatternStatsView {
    let read = Query::PatternStats {
        pattern: None,
        drum_only,
    };
    match query(project, read).unwrap() {
        Response::PatternStats(stats) => stats,
        other => panic!("unexpected {other:?}"),
    }
}

/// Kick on every beat of bar one, eighth-note hats over two bars at
/// alternating velocity, one bass note on the downbeat; the pattern plays
/// at bar 0 for two bars and at bar 4 for four (two loops), with markers at
/// bars 1 and 4.
fn groove_project() -> Project {
    use crate::command::PatternClipSpec;
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let kick = project.channels[0].id;
    let bass = project.channels[1].id;
    let hat = project.channels[2].id;
    run(
        &mut project,
        Command::SetChannel {
            channel: bass,
            setting: ChannelSetting::Name("Bass".into()),
        },
    );
    run(
        &mut project,
        Command::SetSteps {
            pattern,
            channel: kick,
            steps: [true, false, false, false].repeat(4),
            velocity: None,
        },
    );
    let note = |start: u64, key: u8, velocity: f32| NoteSpec {
        start: Tick(start),
        length: Tick(24),
        key,
        velocity: Some(velocity),
        pan: None,
        ..Default::default()
    };
    let hats = (0..16)
        .map(|index| note(index * 48, 60, if index % 2 == 0 { 0.5 } else { 1.0 }))
        .collect();
    for (channel, notes) in [(hat, hats), (bass, vec![note(0, 36, 0.8)])] {
        run(
            &mut project,
            Command::WriteNotes {
                pattern,
                channel,
                notes,
                mode: WriteMode::Add,
            },
        );
    }
    let track = project.playlist.tracks[0].id;
    let clip = |bar: u64, bars: u64| PatternClipSpec {
        track,
        pattern,
        start: Tick(bar * 384),
        length: Some(Tick(bars * 384)),
    };
    run(
        &mut project,
        Command::PlacePatternClips {
            clips: vec![clip(0, 2), clip(4, 4)],
        },
    );
    for (bar, name) in [(1, "Intro"), (4, "Drop")] {
        run(
            &mut project,
            Command::AddTimeMarker {
                at: Tick(bar * 384),
                name: Some(name.into()),
            },
        );
    }
    project
}

#[test]
fn pattern_stats_count_hits_per_lane() {
    let stats = stats(&groove_project(), false);
    let pattern = &stats.patterns[0];
    assert_eq!(pattern.bars, 2);
    assert_eq!(pattern.hits, 21);
    assert_eq!(
        (pattern.hits_per_bar.min, pattern.hits_per_bar.max),
        (8, 13)
    );
    assert!((pattern.hits_per_bar.mean - 10.5).abs() < 1e-6);
    // Kick, hat and bass share tick 0; kick and hat share 96, 192 and 288.
    assert_eq!(pattern.overlaps.stacked_ticks, 4);
    assert_eq!(pattern.overlaps.max_lanes, 3);
    assert!((pattern.overlaps.per_bar - 2.0).abs() < 1e-6);

    let lane = |name: &str| {
        pattern
            .lanes
            .iter()
            .find(|lane| lane.name == name)
            .unwrap_or_else(|| panic!("no lane {name}"))
    };
    let kick = lane("Kick");
    assert!(kick.drum);
    assert_eq!(kick.hits, 4);
    assert_eq!((kick.hits_per_bar.min, kick.hits_per_bar.max), (0, 4));
    assert!((kick.hits_per_bar.mean - 2.0).abs() < 1e-6);
    let steps: Vec<(u32, u32)> = kick.common_steps.iter().map(|s| (s.step, s.hits)).collect();
    assert_eq!(steps, [(0, 1), (4, 1), (8, 1), (12, 1)]);

    let hat = lane("Hat");
    assert_eq!(hat.hits, 16);
    assert_eq!((hat.hits_per_bar.min, hat.hits_per_bar.max), (8, 8));
    let velocity = hat.velocity.unwrap();
    assert!((velocity.mean - 0.75).abs() < 1e-6);
    assert!((velocity.spread - 0.25).abs() < 1e-6);
    assert_eq!((velocity.min, velocity.max), (0.5, 1.0));
    let steps: Vec<(u32, u32)> = hat.common_steps.iter().map(|s| (s.step, s.hits)).collect();
    assert_eq!(steps, [(0, 2), (2, 2), (4, 2), (6, 2)]);

    assert!(!lane("Bass").drum);
}

#[test]
fn pattern_stats_drum_only_drops_other_lanes() {
    let stats = stats(&groove_project(), true);
    let pattern = &stats.patterns[0];
    assert_eq!(pattern.lanes.len(), 2);
    assert!(pattern.lanes.iter().all(|lane| lane.drum));
    assert_eq!(pattern.hits, 20);
    assert_eq!(pattern.overlaps.max_lanes, 2);
    assert!(
        stats
            .sections
            .iter()
            .all(|s| s.elements.iter().all(|e| e.drum))
    );
}

#[test]
fn pattern_stats_follow_markers_and_loops() {
    let project = groove_project();
    let stats = stats(&project, false);
    let summary: Vec<(Option<&str>, u64, u64)> = stats
        .sections
        .iter()
        .map(|section| (section.name.as_deref(), section.start.0, section.end.0))
        .collect();
    assert_eq!(
        summary,
        [
            (None, 0, 384),
            (Some("Intro"), 384, 1536),
            (Some("Drop"), 1536, 3072)
        ]
    );
    let [lead, intro, drop] = &stats.sections[..] else {
        panic!("three sections");
    };
    // Bar 0: four kicks, eight hats and the bass note.
    assert!((lead.drum_hits_per_bar - 12.0).abs() < 1e-6);
    assert!((lead.hits_per_bar - 13.0).abs() < 1e-6);
    // Bars 1 to 3: the rest of the first clip's hats only.
    assert!((intro.drum_hits_per_bar - 8.0 / 3.0).abs() < 1e-5);
    assert_eq!(intro.elements.len(), 1);
    // Bars 4 to 7: the pattern loops twice.
    assert!((drop.drum_hits_per_bar - 10.0).abs() < 1e-6);
    assert_eq!(drop.elements[0].name, "Hat");
    assert_eq!(drop.elements[0].hits, 32);
    assert_eq!(drop.patterns.len(), 1);
    // A 4/4 bar lasts four beats at the project tempo.
    let bar_secs = 4.0 * 60.0 / project.tempo.0;
    assert!((drop.start_secs - 4.0 * bar_secs).abs() < 1e-6);
    assert!((drop.end_secs - 8.0 * bar_secs).abs() < 1e-6);
}

#[test]
fn pattern_stats_use_bar_blocks_without_markers() {
    let mut project = groove_project();
    project.playlist.markers.clear();
    let stats = stats(&project, false);
    let bounds: Vec<(u64, u64)> = stats
        .sections
        .iter()
        .map(|section| (section.start.0, section.end.0))
        .collect();
    assert_eq!(bounds, [(0, 3072)]);
    assert!(stats.sections[0].name.is_none());
}
