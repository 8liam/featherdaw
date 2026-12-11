//! Loop Slicer, Drum Pads and Grain Cloud commands: load a loop, set a pad
//! or grain sample and dump slices to the piano roll.

use std::path::Path;

use studio_analysis::slices::{SliceMode, slice_file};
use studio_core::kits::{dump_slices, load_pad_sample, load_slicer_loop};
use studio_core::{ChannelId, Edit, EditError, PatternId, ProcessorKey, Project};
use studio_plugin::builtin::{GRAIN_ID, MAX_SLICES, SLICER_ID, SlicerLoop, sample_blob};

use super::samples::check_sample_path;
use super::types::Built;
use super::validate;
use crate::command::SliceSpec;
use crate::error::{ControlError, Invalid};
use crate::view::Response;

/// Decodes and slices the loop, then points the slicer at it. Decoding runs
/// here, before the edit, so the edit itself does no file IO.
pub(super) fn load_loop(
    project: &Project,
    channel: ChannelId,
    sample: &Path,
    slicing: SliceSpec,
) -> Result<Built, ControlError> {
    let is_slicer = validate::channel(project, channel)?
        .processor()
        .is_some_and(|config| config.processor.as_str() == SLICER_ID);
    if !is_slicer {
        return Err(EditError::WrongInstrument(channel, SLICER_ID).into());
    }
    check_sample_path(sample)?;
    let mode = match slicing {
        SliceSpec::Onsets => SliceMode::Onsets,
        SliceSpec::Grid { slices } if (1..=MAX_SLICES as u32).contains(&slices) => {
            SliceMode::Grid { slices }
        }
        SliceSpec::Grid { slices } => return Err(Invalid::SliceCount(slices).into()),
    };
    let points = slice_file(sample, mode)?;
    let layout = SlicerLoop::new(sample, points.sample_rate, points.frames, &points.starts);
    let rate = f64::from(layout.sample_rate);
    let starts_secs = layout
        .starts
        .iter()
        .map(|start| *start as f64 / rate)
        .collect();
    let edit = load_slicer_loop(project, channel, &layout)?;
    Ok(Built::new(
        vec![edit],
        Response::LoopSliced {
            channel,
            starts_secs,
        },
    ))
}

pub(super) fn load_pad(
    project: &Project,
    channel: ChannelId,
    pad: u8,
    sample: &Path,
    layer: Option<u8>,
) -> Result<Built, ControlError> {
    validate::channel(project, channel)?;
    check_sample_path(sample)?;
    let edit = load_pad_sample(
        project,
        channel,
        usize::from(pad),
        layer.map(usize::from),
        sample,
    )?;
    Ok(Built::done(vec![edit]))
}

/// Points the Grain Cloud on `channel` at a sample, keeping its parameters.
/// The engine decodes the file when it rebuilds the processor.
pub(super) fn load_grain(
    project: &Project,
    channel: ChannelId,
    sample: &Path,
) -> Result<Built, ControlError> {
    let config = validate::channel(project, channel)?
        .processor()
        .filter(|config| config.processor.as_str() == GRAIN_ID)
        .ok_or(EditError::WrongInstrument(channel, GRAIN_ID))?;
    check_sample_path(sample)?;
    let mut config = config.clone();
    config.state.blob = sample_blob(sample);
    Ok(Built::done(vec![Edit::SetProcessor {
        target: ProcessorKey::Channel(channel),
        config,
    }]))
}

pub(super) fn dump(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
) -> Result<Built, ControlError> {
    validate::channel(project, channel)?;
    validate::pattern(project, pattern)?;
    let edits = dump_slices(project, pattern, channel)?;
    let mut notes = Vec::new();
    let mut removed = 0;
    for edit in &edits {
        match edit {
            Edit::AddNotes { notes: added, .. } => notes.extend(added.iter().map(|note| note.id)),
            Edit::RemoveNotes { ids, .. } => removed += ids.len(),
            _ => {}
        }
    }
    Ok(Built::new(edits, Response::NotesWritten { notes, removed }))
}
