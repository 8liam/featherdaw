#![allow(clippy::unwrap_used, clippy::panic, reason = "test")]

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
        dump_slices(&mut project, pattern, channel, None),
        Err(EditError::NoSlices(channel))
    );
    let edit = load_slicer_loop(&project, channel, &sliced()).unwrap();
    apply(&mut project, edit).unwrap();
    for _ in 0..2 {
        for edit in dump_slices(&mut project, pattern, channel, None).unwrap() {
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
    let edits = dump_slices(&mut project, pattern, channel, None).unwrap();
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
        dump_slices(&mut project, pattern, sampler, None),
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

#[test]
fn shuffled_slices_fill_the_loop_in_a_seeded_order() {
    let (mut project, channel) = with_instrument(SLICER_ID);
    let pattern = project.patterns[0].id;
    let starts: Vec<u64> = vec![0, 6_000, 18_000, 24_000, 36_000, 42_000];
    let layout = SlicerLoop::new(Path::new("/loops/break.wav"), RATE, 48_000, &starts);
    let edit = load_slicer_loop(&project, channel, &layout).unwrap();
    apply(&mut project, edit).unwrap();
    let mut dump = |seed: Option<u64>| -> Vec<(u64, u64, u8)> {
        let edits = dump_slices(&mut project, pattern, channel, seed).unwrap();
        let Some(Edit::AddNotes { notes, .. }) = edits.last() else {
            panic!("no notes: {edits:?}");
        };
        notes
            .iter()
            .map(|note| (note.start.0, note.length.0, note.key))
            .collect()
    };
    let plain = dump(None);
    let shuffled = dump(Some(7));
    assert_eq!(shuffled, dump(Some(7)));
    assert_ne!(shuffled, plain);
    assert_ne!(shuffled, dump(Some(8)));
    // Every slice plays once, back to back, at its own length.
    let mut at = 0;
    for (start, length, key) in &shuffled {
        assert_eq!(*start, at);
        at += length;
        assert!(plain.iter().any(|note| note.1 == *length && note.2 == *key));
    }
    assert_eq!(at, 192);
    let mut keys: Vec<u8> = shuffled.iter().map(|note| note.2).collect();
    keys.sort_unstable();
    assert_eq!(keys, [60, 61, 62, 63, 64, 65]);
}

#[test]
fn moved_markers_keep_the_loop_and_the_slice_settings() {
    let (mut project, channel) = with_instrument(SLICER_ID);
    assert_eq!(
        set_slice_starts(&project, channel, &[0]),
        Err(EditError::NoSlices(channel))
    );
    let mut config = project
        .channel(channel)
        .unwrap()
        .processor()
        .unwrap()
        .clone();
    config.state.blob = sliced().blob();
    // Slice 3 Pitch.
    let pitch = |slice: u32| studio_plugin::ParamId(5 + 4 * (slice - 1));
    config.state.set_param(pitch(3), Some(5.0));
    let target = crate::project::ProcessorKey::Channel(channel);
    apply(&mut project, Edit::SetProcessor { target, config }).unwrap();
    // A new marker inside slice 2 moves slice 3 to 4.
    let edit = set_slice_starts(&project, channel, &[30_000, 0, 20_000, 12_000]).unwrap();
    apply(&mut project, edit).unwrap();
    let state = &project.channel(channel).unwrap().processor().unwrap().state;
    let layout = SlicerLoop::from_blob(&state.blob).unwrap();
    assert_eq!(layout.path, sliced().path);
    assert_eq!(layout.starts, [0, 12_000, 20_000, 30_000]);
    assert_eq!(state.param(pitch(3)), None);
    assert_eq!(state.param(pitch(4)), Some(5.0));
}

fn lane(project: &Project, channel: ChannelId) -> Vec<(u64, u64, u8)> {
    let lane = project.patterns[0].lane(channel).unwrap();
    lane.notes
        .iter()
        .map(|note| (note.start.0, note.length.0, note.key))
        .collect()
}

fn chop(project: &mut Project, channel: ChannelId, chops: &ChopPattern) -> WrittenChops {
    let pattern = project.patterns[0].id;
    let written = write_chops(project, pattern, channel, chops).unwrap();
    for edit in written.edits.clone() {
        apply(project, edit).unwrap();
    }
    written
}

#[test]
fn a_chop_pattern_plays_a_sequence_with_rolls_and_pitches() {
    let (mut project, channel) = with_instrument(SLICER_ID);
    let edit = load_slicer_loop(&project, channel, &sliced()).unwrap();
    apply(&mut project, edit).unwrap();
    let mut chops = ChopPattern {
        order: ChopOrder::Sequence(vec![2, 0]),
        hits: [0, 48, 96].map(Tick).to_vec(),
        end: Tick(192),
        pitches: Vec::new(),
        rolls: vec![ChopRoll {
            hit: 1,
            repeats: 8,
            step: Tick(12),
            semitones: 1.0,
        }],
    };
    let written = chop(&mut project, channel, &chops);
    assert_eq!(written.slices, [2, 0, 2]);
    // The roll stops at the next hit after 4 of 8 repeats. Its first repeat
    // is the slice's own key and the others get new ones above the slices.
    assert_eq!(
        lane(&project, channel),
        [
            (0, 48, 62),
            (48, 12, 60),
            (60, 12, 63),
            (72, 12, 64),
            (84, 12, 65),
            (96, 96, 62)
        ]
    );
    // The same pitch again uses the same key, and other notes are replaced.
    chops.rolls.clear();
    chops.order = ChopOrder::Original;
    chops.pitches = vec![2.0, 0.0];
    chop(&mut project, channel, &chops);
    assert_eq!(
        lane(&project, channel),
        [(0, 48, 64), (48, 48, 61), (96, 96, 66)]
    );
    chops.order = ChopOrder::Sequence(vec![3]);
    let pattern = project.patterns[0].id;
    assert_eq!(
        write_chops(&mut project, pattern, channel, &chops),
        Err(EditError::NoSuchSlice(3, 3))
    );
}

#[test]
fn random_chops_repeat_for_a_seed_and_never_repeat_a_slice() {
    let (mut project, channel) = with_instrument(SLICER_ID);
    let edit = load_slicer_loop(&project, channel, &sliced()).unwrap();
    apply(&mut project, edit).unwrap();
    let chops = |seed, roll_chance| ChopPattern {
        order: ChopOrder::Random { seed, roll_chance },
        hits: (0..32).map(|hit| Tick(hit * 48)).collect(),
        end: Tick(32 * 48),
        pitches: Vec::new(),
        rolls: Vec::new(),
    };
    let first = chop(&mut project, channel, &chops(3, 0.0));
    assert!(first.slices.windows(2).all(|pair| pair[0] != pair[1]));
    assert_eq!(first.notes, 32);
    let again = chop(&mut project, channel, &chops(3, 0.0));
    assert_eq!(again.slices, first.slices);
    let other = chop(&mut project, channel, &chops(4, 0.0));
    assert_ne!(other.slices, first.slices);
    let rolled = chop(&mut project, channel, &chops(3, 1.0));
    assert_eq!(rolled.notes, 32 * 4);
}

#[test]
fn dumping_leaves_the_pauses_between_slices() {
    let (mut project, channel) = with_instrument(SLICER_ID);
    let voice = sliced().with_spans(&[(0, 6_000), (12_000, 24_000)]);
    let edit = load_slicer_loop(&project, channel, &voice).unwrap();
    apply(&mut project, edit).unwrap();
    let pattern = project.patterns[0].id;
    for edit in dump_slices(&mut project, pattern, channel, None).unwrap() {
        apply(&mut project, edit).unwrap();
    }
    assert_eq!(lane(&project, channel), [(0, 24, 60), (48, 48, 61)]);
}
