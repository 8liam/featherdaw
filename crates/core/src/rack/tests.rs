#![allow(clippy::unwrap_used, reason = "test")]

use super::*;
use crate::edit::ChannelField;
use crate::edit::{Edit, apply};
use crate::error::EditError;
use crate::ids::MixerTrackIndex;
use crate::project::{PatternLength, Project};
use crate::time::{Tick, ticks_per_step};

fn project() -> (Project, crate::ids::PatternId) {
    let mut project = Project::new_default();
    let pattern = project.patterns[0].id;
    let edit = Edit::SetPattern {
        id: pattern,
        field: crate::edit::PatternField::Length(PatternLength::Steps(16)),
    };
    apply(&mut project, edit).unwrap();
    (project, pattern)
}

fn apply_all(project: &mut Project, edits: Vec<Edit>) {
    for edit in edits {
        apply(project, edit).unwrap();
    }
}

#[test]
fn swing_moves_only_odd_grid_steps() {
    let step = ticks_per_step().0;
    assert_eq!(swung_start(Tick(0), 1.0), Tick(0));
    assert_eq!(swung_start(Tick(2 * step), 1.0), Tick(2 * step));
    assert_eq!(swung_start(Tick(step + 1), 1.0), Tick(step + 1));
    assert_eq!(swung_start(Tick(step), 0.0), Tick(step));
    assert_eq!(swung_start(Tick(step), f32::NAN), Tick(step));
    assert_eq!(swung_start(Tick(step), 1.0), Tick(step + step / 2));
    assert_eq!(swung_start(Tick(3 * step), 0.5), Tick(3 * step + step / 4));
}

#[test]
fn fill_replaces_steps_every_n() {
    let (mut project, pattern) = project();
    let channel = project.channels[0].id;
    let edits = fill_steps(&mut project, pattern, channel, FillEvery::MIN, 0, 1.0).unwrap();
    apply_all(&mut project, edits);
    let every = FillEvery::new(4).unwrap();
    let edits = fill_steps(&mut project, pattern, channel, every, 0, 0.5).unwrap();
    apply_all(&mut project, edits);
    let lane = project.pattern(pattern).unwrap().lane(channel).unwrap();
    let starts = lane
        .notes
        .iter()
        .map(|note| note.start.0)
        .collect::<Vec<_>>();
    let step = ticks_per_step().0;
    assert_eq!(starts, vec![0, 4 * step, 8 * step, 12 * step]);
    assert!(lane.notes.iter().all(|note| note.velocity == 0.5));
}

#[test]
fn fill_starts_at_the_offset() {
    let (mut project, pattern) = project();
    let channel = project.channels[0].id;
    let every = FillEvery::new(4).unwrap();
    let edits = fill_steps(&mut project, pattern, channel, every, 0, 1.0).unwrap();
    apply_all(&mut project, edits);
    let edits = fill_steps(&mut project, pattern, channel, every, 2, 1.0).unwrap();
    apply_all(&mut project, edits);
    let step = ticks_per_step().0;
    let starts = project
        .pattern(pattern)
        .unwrap()
        .lane(channel)
        .unwrap()
        .notes
        .iter()
        .map(|note| note.start.0 / step)
        .collect::<Vec<_>>();
    assert_eq!(starts, vec![2, 6, 10, 14]);
}

#[test]
fn fill_on_a_key_keeps_steps_on_other_keys() {
    let (mut project, pattern) = project();
    let channel = project.channels[0].id;
    let every = FillEvery::new(4).unwrap();
    let kick = fill_steps_on(&mut project, pattern, channel, every, 0, 1.0, Some(36)).unwrap();
    apply_all(&mut project, kick);
    let snare = fill_steps_on(&mut project, pattern, channel, every, 2, 1.0, Some(38)).unwrap();
    apply_all(&mut project, snare);
    let again = fill_steps_on(&mut project, pattern, channel, every, 0, 1.0, Some(38)).unwrap();
    apply_all(&mut project, again);
    let step = ticks_per_step().0;
    let mut notes = project
        .pattern(pattern)
        .unwrap()
        .lane(channel)
        .unwrap()
        .notes
        .iter()
        .map(|note| (note.key, note.start.0 / step))
        .collect::<Vec<_>>();
    notes.sort_unstable();
    let expected: Vec<(u8, u64)> = [36, 38]
        .into_iter()
        .flat_map(|key| [0, 4, 8, 12].map(|step| (key, step)))
        .collect();
    assert_eq!(notes, expected);
}

#[test]
fn clone_copies_notes_below_the_source() {
    let (mut project, pattern) = project();
    let source = project.channels[1].id;
    let edits = fill_steps(
        &mut project,
        pattern,
        source,
        FillEvery::new(2).unwrap(),
        0,
        1.0,
    )
    .unwrap();
    apply_all(&mut project, edits);
    let (edits, cloned) = clone_channels(&mut project, &[source]).unwrap();
    apply_all(&mut project, edits);
    assert_eq!(cloned.len(), 1);
    assert_eq!(project.channels[2].id, cloned[0]);
    assert!(
        project.channels[2]
            .name
            .ends_with(crate::config::CLONED_CHANNEL_SUFFIX)
    );
    let lanes = project.pattern(pattern).unwrap();
    assert_eq!(
        lanes.lane(cloned[0]).unwrap().notes.len(),
        lanes.lane(source).unwrap().notes.len()
    );
    let missing = crate::ids::ChannelId(9999);
    assert_eq!(
        clone_channels(&mut project, &[missing]),
        Err(EditError::ChannelNotFound(missing))
    );
}

#[test]
fn free_routes_skip_used_inserts() {
    let (mut project, _) = project();
    let first = project.channels[0].id;
    let second = project.channels[1].id;
    apply(
        &mut project,
        Edit::SetChannel {
            id: first,
            field: ChannelField::MixerTrack(MixerTrackIndex(1)),
        },
    )
    .unwrap();
    let routes = free_track_routes(&project, &[second]).unwrap();
    assert_eq!(routes, vec![(second, MixerTrackIndex(2))]);
}

#[test]
fn swing_edit_checks_its_range() {
    let (mut project, _) = project();
    assert_eq!(
        apply(&mut project, Edit::SetSwing { swing: 1.5 }),
        Err(EditError::InvalidSwing)
    );
    let undo = apply(&mut project, Edit::SetSwing { swing: 0.25 }).unwrap();
    assert_eq!(project.swing, 0.25);
    apply(&mut project, undo).unwrap();
    assert_eq!(project.swing, 0.0);
}

#[test]
fn files_without_swing_load_straight() {
    let (project, _) = project();
    let mut json = serde_json::to_value(&project).unwrap();
    json.as_object_mut().unwrap().remove("swing");
    let loaded: Project = serde_json::from_value(json).unwrap();
    assert_eq!(loaded.swing, 0.0);
}

fn steps_of(project: &Project, pattern: crate::ids::PatternId) -> Vec<u64> {
    let channel = project.channels[0].id;
    project
        .pattern(pattern)
        .and_then(|pattern| pattern.lane(channel))
        .map_or_else(Vec::new, |lane| {
            let mut starts = lane
                .notes
                .iter()
                .map(|note| note.start.0 / ticks_per_step().0)
                .collect::<Vec<_>>();
            starts.sort_unstable();
            starts
        })
}

#[test]
fn transform_steps_shifts_reverses_and_randomizes_inside_the_loop() {
    let (mut project, pattern) = project();
    let channel = project.channels[0].id;
    let every = FillEvery::new(4).unwrap();
    let edits = fill_steps(&mut project, pattern, channel, every, 0, 0.8).unwrap();
    apply_all(&mut project, edits);
    let edits = transform_steps(
        &mut project,
        pattern,
        channel,
        StepTransform::Shift(-1),
        None,
    )
    .unwrap();
    apply_all(&mut project, edits);
    assert_eq!(steps_of(&project, pattern), vec![3, 7, 11, 15]);
    let edits =
        transform_steps(&mut project, pattern, channel, StepTransform::Reverse, None).unwrap();
    apply_all(&mut project, edits);
    assert_eq!(steps_of(&project, pattern), vec![0, 4, 8, 12]);

    // Inside a 6-step loop only steps 0 and 4 move; step 8 and 12 stay.
    project.channels[0].loop_steps = Some(6);
    let edits =
        transform_steps(&mut project, pattern, channel, StepTransform::Reverse, None).unwrap();
    apply_all(&mut project, edits);
    assert_eq!(steps_of(&project, pattern), vec![1, 5, 8, 12]);
    project.channels[0].loop_steps = None;

    let random = StepTransform::Randomize {
        seed: 42,
        density: 0.5,
        velocity: 0.8,
    };
    let edits = transform_steps(&mut project, pattern, channel, random, None).unwrap();
    apply_all(&mut project, edits);
    let first = steps_of(&project, pattern);
    assert!(!first.is_empty() && first.len() < 16, "{first:?}");
    let edits = transform_steps(&mut project, pattern, channel, random, None).unwrap();
    apply_all(&mut project, edits);
    assert_eq!(
        steps_of(&project, pattern),
        first,
        "a seed gives the same steps"
    );
    let full = StepTransform::Randomize {
        seed: 1,
        density: 1.0,
        velocity: 0.8,
    };
    let edits = transform_steps(&mut project, pattern, channel, full, None).unwrap();
    apply_all(&mut project, edits);
    assert_eq!(steps_of(&project, pattern).len(), 16);
}

#[test]
fn channel_steps_clamps_the_loop_to_the_pattern() {
    let mut channel = crate::project::Channel::sampler(crate::ids::ChannelId(1), "Kick");
    assert_eq!(channel_steps(&channel, 16), 16);
    channel.loop_steps = Some(5);
    assert_eq!(channel_steps(&channel, 16), 5);
    channel.loop_steps = Some(40);
    assert_eq!(channel_steps(&channel, 16), 16);
}

#[test]
fn loops_repeat_early_notes_and_drop_late_ones() {
    let starts = |start, every: Option<u64>| {
        loop_starts(Tick(start), every.map(Tick), Tick(192))
            .map(|tick| tick.0)
            .collect::<Vec<_>>()
    };
    assert_eq!(starts(24, None), vec![24]);
    assert_eq!(starts(24, Some(72)), vec![24, 96, 168]);
    assert_eq!(starts(48, Some(72)), vec![48, 120]);
    assert!(starts(72, Some(72)).is_empty());
}

#[test]
fn loop_lengths_read_as_bars_beats_and_steps() {
    use crate::time::TimeSignature;
    let common = TimeSignature::default();
    let compound = TimeSignature {
        numerator: 6,
        denominator: 8,
    };
    assert_eq!((steps_per_bar(common), steps_per_bar(compound)), (16, 12));
    assert_eq!(steps_per_signature_beat(common), 4);
    assert_eq!(steps_per_signature_beat(compound), 2);
    assert_eq!(bar_beat_step(16, common), "1:0:0");
    assert_eq!(bar_beat_step(23, common), "1:1:3");
    assert_eq!(bar_beat_step(15, compound), "1:1:1");
}

#[test]
fn a_time_shift_delays_inside_the_pattern() {
    assert_eq!(shifted_start(Tick(24), 0.0, Tick(192)), Tick(24));
    assert_eq!(shifted_start(Tick(24), 0.5, Tick(192)), Tick(36));
    assert_eq!(shifted_start(Tick(180), 1.0, Tick(192)), Tick(191));
}

#[test]
fn groups_rename_merge_and_delete_on_every_channel() {
    let (mut project, _) = project();
    project.channels[0].group = Some("Drums".into());
    project.channels[1].group = Some("Perc".into());
    assert_eq!(channel_groups(&project), vec!["Drums", "Perc"]);
    assert!(rename_channel_group(&project, "Drums", Some("Drums")).is_empty());
    let edits = rename_channel_group(&project, "Drums", Some("Perc"));
    apply_all(&mut project, edits);
    assert_eq!(channel_groups(&project), vec!["Perc"]);
    let edits = rename_channel_group(&project, "Perc", None);
    assert_eq!(edits.len(), 2);
    apply_all(&mut project, edits);
    assert!(channel_groups(&project).is_empty());
}
