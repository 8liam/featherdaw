#![allow(clippy::unwrap_used, reason = "test")]

use std::path::Path;

use studio_plugin::builtin::{PADS_ID, PadKit, SLICER_BASE_KEY, SLICER_ID, SlicerLoop};
use studio_plugin::{ProcessorConfig, ProcessorId};

use super::*;
use crate::edit::{Edit, apply};
use crate::error::EditError;
use crate::ids::ChannelId;
use crate::project::{Channel, Project};
use crate::time::{Bpm, Tick};

const RATE: u32 = 48_000;

fn with_instrument(id: &str) -> (Project, ChannelId) {
    let mut project = Project::new_default();
    project.tempo = Bpm(120.0);
    let channel = project.allocate_channel_id();
    let config = ProcessorConfig::new(ProcessorId::new(id));
    let edit = Edit::AddChannel {
        channel: Channel::instrument(channel, "kit", config),
        index: project.channels.len(),
    };
    apply(&mut project, edit).unwrap();
    (project, channel)
}

fn sliced() -> SlicerLoop {
    // 0 s, 0.25 s and 0.625 s into a one second loop.
    SlicerLoop::new(
        Path::new("/loops/break.wav"),
        RATE,
        48_000,
        &[0, 12_000, 30_000],
    )
}

#[test]
fn dumped_notes_start_on_the_slice_starts() {
    let (mut project, channel) = with_instrument(SLICER_ID);
    let pattern = project.patterns[0].id;
    assert_eq!(
        dump_slices(&mut project, pattern, channel),
        Err(EditError::NoSlices(channel))
    );
    let edit = load_slicer_loop(&project, channel, &sliced()).unwrap();
    apply(&mut project, edit).unwrap();
    for _ in 0..2 {
        for edit in dump_slices(&mut project, pattern, channel).unwrap() {
            apply(&mut project, edit).unwrap();
        }
    }
    // 120 BPM at 96 ticks per beat: 192 ticks per second.
    let lane = project.pattern(pattern).unwrap().lane(channel).unwrap();
    let notes: Vec<_> = lane
        .notes
        .iter()
        .map(|note| (note.start, note.length, note.key))
        .collect();
    assert_eq!(
        notes,
        vec![
            (Tick(0), Tick(48), 60),
            (Tick(48), Tick(72), 61),
            (Tick(120), Tick(72), 62),
        ]
    );
}

#[test]
fn dump_follows_the_base_key_and_checks_the_instrument() {
    let (mut project, channel) = with_instrument(SLICER_ID);
    let pattern = project.patterns[0].id;
    let mut config = project
        .channel(channel)
        .unwrap()
        .processor()
        .unwrap()
        .clone();
    config.state.set_param(SLICER_BASE_KEY, Some(48.0));
    config.state.blob = sliced().blob();
    let edit = Edit::SetProcessor {
        target: crate::project::ProcessorKey::Channel(channel),
        config,
    };
    apply(&mut project, edit).unwrap();
    let edits = dump_slices(&mut project, pattern, channel).unwrap();
    let notes = edits
        .iter()
        .find_map(|edit| match edit {
            Edit::AddNotes { notes, .. } => Some(notes),
            _ => None,
        })
        .unwrap();
    assert_eq!(notes[0].key, 48);

    let sampler = project.channels[0].id;
    assert_eq!(
        dump_slices(&mut project, pattern, sampler),
        Err(EditError::WrongInstrument(sampler, SLICER_ID))
    );
}

#[test]
fn pad_samples_keep_the_rest_of_the_kit() {
    let (mut project, channel) = with_instrument(PADS_ID);
    let path = Path::new("/samples/snare.wav");
    let edit = load_pad_sample(&project, channel, 1, None, path).unwrap();
    apply(&mut project, edit).unwrap();
    let blob = &project
        .channel(channel)
        .unwrap()
        .processor()
        .unwrap()
        .state
        .blob;
    let kit = PadKit::from_blob(blob).unwrap();
    assert_eq!(kit.pad_name(1).as_deref(), Some("snare.wav"));
    assert_eq!(kit.pads[0], PadKit::default().pads[0]);
    assert!(load_pad_sample(&project, channel, 16, None, path).is_err());
    assert!(load_slicer_loop(&project, channel, &sliced()).is_err());
}
