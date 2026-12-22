//! Loop Slicer and Drum Pads edits.

use std::path::Path;

use studio_plugin::ProcessorConfig;
use studio_plugin::builtin::{
    PADS_ID, PadKit, SLICER_ID, SlicerLoop, move_slice_params, slice_sources, slicer_base_key,
};

use crate::edit::{Edit, SplitMix};
use crate::error::EditError;
use crate::ids::{ChannelId, PatternId};
use crate::project::{Note, NoteExpression, ProcessorKey, Project};
use crate::time::{Tick, frames_per_tick};

/// Velocity of dumped slice notes: full, so each slice plays at its own gain.
const DUMP_VELOCITY: f32 = 1.0;

/// The processor of `channel` when it is a `kind` instrument.
pub(super) fn instrument<'a>(
    project: &'a Project,
    channel: ChannelId,
    kind: &'static str,
) -> Result<&'a ProcessorConfig, EditError> {
    project
        .channel(channel)
        .ok_or(EditError::ChannelNotFound(channel))?
        .processor()
        .filter(|config| config.processor.as_str() == kind)
        .ok_or(EditError::WrongInstrument(channel, kind))
}

pub(super) fn set_blob(channel: ChannelId, mut config: ProcessorConfig, layout: Vec<u8>) -> Edit {
    config.state.blob.0 = layout;
    Edit::SetProcessor {
        target: ProcessorKey::Channel(channel),
        config,
    }
}

/// Points the Loop Slicer on `channel` at a sliced loop, keeping its
/// parameters. The engine decodes the file when it rebuilds the processor.
pub fn load_slicer_loop(
    project: &Project,
    channel: ChannelId,
    layout: &SlicerLoop,
) -> Result<Edit, EditError> {
    let config = instrument(project, channel, SLICER_ID)?.clone();
    Ok(set_blob(channel, config, layout.blob().0))
}

/// Cuts the loop already on `channel` at other `starts`, in frames of the
/// loop file. Per-slice settings follow their audio: see `slice_sources`.
pub fn set_slice_starts(
    project: &Project,
    channel: ChannelId,
    starts: &[u64],
) -> Result<Edit, EditError> {
    let mut config = instrument(project, channel, SLICER_ID)?.clone();
    let old = SlicerLoop::from_blob(&config.state.blob).ok_or(EditError::NoSlices(channel))?;
    let new = old.with_starts(starts);
    let sources = slice_sources(&old.starts, &new.starts);
    move_slice_params(&mut config.state, &sources);
    Ok(set_blob(channel, config, new.blob().0))
}

/// Sets one sample of a Drum Pads pad on `channel`: every layer when `layer`
/// is `None`, otherwise that velocity layer. Keeps the pad parameters.
pub fn load_pad_sample(
    project: &Project,
    channel: ChannelId,
    pad: usize,
    layer: Option<usize>,
    path: &Path,
) -> Result<Edit, EditError> {
    let config = instrument(project, channel, PADS_ID)?.clone();
    let mut kit = PadKit::from_blob(&config.state.blob).unwrap_or_default();
    kit.set_sample(pad, layer, path)?;
    Ok(set_blob(channel, config, kit.blob().0))
}

/// Edits that replace the lane of `channel` in `pattern` with one note per
/// slice, so the pattern replays the loop at the project tempo. Each slice
/// plays on its home key from its start until it ends; slices past MIDI key
/// 127 are left out. With `shuffle` the slices come one after
/// another in a random order, the same order for the same seed.
pub fn dump_slices(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    shuffle: Option<u64>,
) -> Result<Vec<Edit>, EditError> {
    let config = instrument(project, channel, SLICER_ID)?;
    let layout = SlicerLoop::from_blob(&config.state.blob).ok_or(EditError::NoSlices(channel))?;
    let base = slicer_base_key(&config.state);
    project
        .pattern(pattern)
        .ok_or(EditError::PatternNotFound(pattern))?;
    let scale = frames_per_tick(layout.sample_rate, project.tempo);
    let tick = |frame: u64| (frame as f64 / scale).round() as u64;
    // Slices with their keys, in play order.
    let mut order: Vec<(usize, u8)> = (0..layout.starts.len())
        .filter_map(|slice| Some((slice, layout.key_of(base, slice, 0)?)))
        .collect();
    if let Some(seed) = shuffle {
        let mut random = SplitMix(seed);
        for last in (1..order.len()).rev() {
            order.swap(last, random.below(last + 1));
        }
    }
    let mut at = layout.starts.first().copied().unwrap_or_default();
    let mut added = Vec::with_capacity(order.len());
    for (index, key) in order {
        if shuffle.is_none() {
            // Pauses between slices stay in the replayed loop.
            at = layout.starts[index];
        }
        let first = tick(at);
        at += layout.slice_end(index) - layout.starts[index];
        let end = tick(at);
        added.push(slice_note(project, Tick(first), Tick(end), key));
    }
    Ok(replace_lane(project, pattern, channel, added))
}

/// A full-velocity note that plays a slice from `start` to `end`.
pub(super) fn slice_note(project: &mut Project, start: Tick, end: Tick, key: u8) -> Note {
    Note {
        id: project.allocate_note_id(),
        start,
        length: Tick(end.saturating_sub(start).0.max(1)),
        key,
        velocity: DUMP_VELOCITY,
        pan: 0.0,
        muted: false,
        expr: NoteExpression::default(),
    }
}

/// Edits that swap every note of `channel` in `pattern` for `notes`.
pub(super) fn replace_lane(
    project: &Project,
    pattern: PatternId,
    channel: ChannelId,
    notes: Vec<Note>,
) -> Vec<Edit> {
    let removed: Vec<_> = project
        .pattern(pattern)
        .and_then(|found| found.lane(channel))
        .map(|lane| lane.notes.iter().map(|note| note.id).collect())
        .unwrap_or_default();
    let mut edits = Vec::with_capacity(2);
    if !removed.is_empty() {
        edits.push(Edit::RemoveNotes {
            pattern,
            channel,
            ids: removed,
        });
    }
    edits.push(Edit::AddNotes {
        pattern,
        channel,
        notes,
    });
    edits
}
