//! Loop Slicer and Drum Pads edits.

use std::path::Path;

use studio_plugin::ProcessorConfig;
use studio_plugin::builtin::{PADS_ID, PadKit, SLICER_ID, SlicerLoop, slicer_base_key};

use crate::config::MIDI_KEY_MAX;
use crate::edit::Edit;
use crate::error::EditError;
use crate::ids::{ChannelId, PatternId};
use crate::project::{Note, NoteExpression, ProcessorKey, Project};
use crate::time::{Tick, frames_per_tick};

/// Velocity of dumped slice notes: full, so each slice plays at its own gain.
const DUMP_VELOCITY: f32 = 1.0;

/// The processor of `channel` when it is a `kind` instrument.
fn instrument<'a>(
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

fn set_blob(channel: ChannelId, mut config: ProcessorConfig, layout: Vec<u8>) -> Edit {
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
/// slice, so the pattern replays the loop at the project tempo. Slice n
/// plays on base key + n from its start until the next slice starts; slices
/// past MIDI key 127 are left out.
pub fn dump_slices(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
) -> Result<Vec<Edit>, EditError> {
    let config = instrument(project, channel, SLICER_ID)?;
    let layout = SlicerLoop::from_blob(&config.state.blob).ok_or(EditError::NoSlices(channel))?;
    let base = slicer_base_key(&config.state);
    let found = project
        .pattern(pattern)
        .ok_or(EditError::PatternNotFound(pattern))?;
    let removed: Vec<_> = found
        .lane(channel)
        .map(|lane| lane.notes.iter().map(|note| note.id).collect())
        .unwrap_or_default();
    let scale = frames_per_tick(layout.sample_rate, project.tempo);
    let tick = |frame: u64| (frame as f64 / scale).round() as u64;
    let mut added = Vec::with_capacity(layout.starts.len());
    for (index, start) in layout.starts.iter().enumerate() {
        let Some(key) = u8::try_from(index)
            .ok()
            .and_then(|index| base.checked_add(index))
            .filter(|key| *key <= MIDI_KEY_MAX)
        else {
            break;
        };
        let first = tick(*start);
        let end = tick(layout.slice_end(index));
        added.push(Note {
            id: project.allocate_note_id(),
            start: Tick(first),
            length: Tick(end.saturating_sub(first).max(1)),
            key,
            velocity: DUMP_VELOCITY,
            pan: 0.0,
            muted: false,
            expr: NoteExpression::default(),
        });
    }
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
        notes: added,
    });
    Ok(edits)
}
