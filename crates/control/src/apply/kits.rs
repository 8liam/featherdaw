//! Loop Slicer, Drum Pads and Grain Cloud commands: load and cut a loop, set
//! a pad, grain or resynthesis sample and dump slices to the piano roll.

use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};

use studio_analysis::slices::{BeatTempo, OnsetSlicing, SliceMode, slice_file};
use studio_core::kits::{dump_slices, load_pad_sample, load_slicer_loop, set_slice_starts};
use studio_core::{
    ChannelId, Edit, EditError, PPQ, PatternId, ProcessorKey, Project, ticks_per_bar,
};
use studio_plugin::builtin::{
    FILAMENT_ID, GRAIN_ID, MAX_SLICES, SLICER_ID, SlicerLoop, check_resynthesis, is_picture,
    resynthesis_pending, sample_blob, set_resynthesis,
};

use super::config::SAMPLE_READERS;
use super::config::slicing::*;
use super::samples::check_sample_path;
use super::types::Built;
use super::validate;
use crate::command::{Command, SliceSpec};
use crate::error::{ControlError, Invalid};
use crate::view::Response;

/// Decodes and slices the loop, then points the slicer at it. Without a
/// sample it cuts the loop already loaded again. Decoding runs here, before
/// the edit, so the edit itself does no file IO.
pub(super) fn load_loop(
    project: &Project,
    channel: ChannelId,
    sample: Option<&Path>,
    slicing: &SliceSpec,
) -> Result<Built, ControlError> {
    let config = validate::channel(project, channel)?
        .processor()
        .filter(|config| config.processor.as_str() == SLICER_ID)
        .ok_or(EditError::WrongInstrument(channel, SLICER_ID))?;
    if let Some(sample) = sample {
        check_sample_path(sample)?;
    }
    let loaded = SlicerLoop::from_blob(&config.state.blob);
    let (layout, bpm, edit) = match (slicing, sample) {
        // Moving markers needs no decoding, and settings follow the slices.
        (SliceSpec::Markers { starts_secs }, None) => {
            let loaded = loaded.ok_or(EditError::NoSlices(channel))?;
            let starts = marker_frames(starts_secs, loaded.sample_rate, loaded.frames)?;
            let edit = set_slice_starts(project, channel, &starts)?;
            (loaded.with_starts(&starts), None, edit)
        }
        (slicing, sample) => {
            let mode = slice_mode(project, slicing)?;
            let points = match (sample, &loaded) {
                (Some(sample), _) => slice_file(sample, mode)?,
                (None, Some(loaded)) => {
                    let path = loaded
                        .file()
                        .ok_or_else(|| Invalid::SamplePath(PathBuf::from(&loaded.path)))?;
                    slice_file(&path, mode)?
                }
                (None, None) => return Err(EditError::NoSlices(channel).into()),
            };
            let starts = match slicing {
                SliceSpec::Markers { starts_secs } => {
                    marker_frames(starts_secs, points.sample_rate, points.frames)?
                }
                _ => points.starts,
            };
            // The saved path is kept as is, so a pack reference stays one.
            let mut layout = SlicerLoop::new(
                sample.unwrap_or(Path::new("")),
                points.sample_rate,
                points.frames,
                &starts,
            );
            if let (None, Some(loaded)) = (sample, loaded) {
                layout.path = loaded.path;
            }
            let edit = load_slicer_loop(project, channel, &layout)?;
            (layout, points.bpm, edit)
        }
    };
    let rate = f64::from(layout.sample_rate);
    let starts_secs = layout
        .starts
        .iter()
        .map(|start| *start as f64 / rate)
        .collect();
    Ok(Built::new(
        vec![edit],
        Response::LoopSliced {
            channel,
            starts_secs,
            bpm,
        },
    ))
}

/// How the analysis cuts for `slicing`. Markers need only the loop's length,
/// so they ask for the cheapest cut.
fn slice_mode(project: &Project, slicing: &SliceSpec) -> Result<SliceMode, Invalid> {
    Ok(match *slicing {
        SliceSpec::Onsets {
            sensitivity,
            min_length_ms,
        } => {
            let default = OnsetSlicing::default();
            let sensitivity = sensitivity.unwrap_or(default.sensitivity);
            setting(SENSITIVITY, f64::from(sensitivity), SENSITIVITY_RANGE)?;
            let min_length_secs = match min_length_ms {
                Some(ms) => setting(MIN_LENGTH, ms, MIN_LENGTH_RANGE)? / MS_PER_SEC,
                None => default.min_length_secs,
            };
            SliceMode::Onsets(OnsetSlicing {
                sensitivity,
                min_length_secs,
            })
        }
        SliceSpec::Grid { slices } if (1..=MAX_SLICES as u32).contains(&slices) => {
            SliceMode::Grid { slices }
        }
        SliceSpec::Grid { slices } => return Err(Invalid::SliceCount(slices)),
        SliceSpec::Beats { beats, bpm } => SliceMode::Beats {
            beats: setting(BEATS, beats, BEATS_RANGE)?,
            tempo: match bpm {
                Some(bpm) => BeatTempo::Fixed(validate::tempo(bpm)?),
                None => BeatTempo::Detect {
                    song_bpm: project.tempo.0,
                    beats_per_bar: ticks_per_bar(project.time_signature).0 as f64 / f64::from(PPQ),
                },
            },
        },
        SliceSpec::Markers { .. } => SliceMode::Grid { slices: 1 },
    })
}

fn setting(name: &'static str, value: f64, range: RangeInclusive<f64>) -> Result<f64, Invalid> {
    if range.contains(&value) {
        return Ok(value);
    }
    Err(Invalid::SliceSetting {
        name,
        value,
        min: *range.start(),
        max: *range.end(),
    })
}

fn marker_frames(secs: &[f64], sample_rate: u32, frames: u64) -> Result<Vec<u64>, Invalid> {
    if !(1..=MAX_SLICES).contains(&secs.len()) {
        let count = u32::try_from(secs.len()).unwrap_or(u32::MAX);
        return Err(Invalid::SliceCount(count));
    }
    let rate = f64::from(sample_rate);
    let length = frames as f64;
    secs.iter()
        .map(|start| {
            let frame = (start * rate).round();
            if (0.0..length).contains(&frame) {
                Ok(frame as u64)
            } else {
                Err(Invalid::SliceMarker(*start, length / rate))
            }
        })
        .collect()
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

/// Points the Grain Cloud or Filament on `channel` at a sample, keeping its
/// parameters; Filament also takes a PNG and switches its source to the file.
/// The engine decodes the file when it rebuilds the processor. Filament's is
/// analyzed here too, so a bad file is refused, and the engine finds it done.
pub(super) fn load_grain(
    project: &Project,
    channel: ChannelId,
    sample: &Path,
) -> Result<Built, ControlError> {
    let mut config = validate::channel(project, channel)?
        .processor()
        .cloned()
        .ok_or(EditError::WrongInstrument(channel, SAMPLE_READERS))?;
    match config.processor.as_str() {
        GRAIN_ID => {
            check_sample_path(sample)?;
            config.state.blob = sample_blob(sample);
        }
        FILAMENT_ID => {
            if !(is_picture(sample) && sample.is_absolute() && sample.is_file()) {
                check_sample_path(sample)?;
            }
            check_resynthesis(sample).map_err(|error| Invalid::Resynthesis(error.to_string()))?;
            set_resynthesis(&mut config.state, sample);
        }
        _ => return Err(EditError::WrongInstrument(channel, SAMPLE_READERS).into()),
    }
    Ok(Built::done(vec![Edit::SetProcessor {
        target: ProcessorKey::Channel(channel),
        config,
    }]))
}

/// The files `commands` give to a Filament that still have to be analyzed, so
/// the app can do that off its main thread before it applies them. A channel
/// the project lacks may be one an earlier command adds, so it counts.
pub fn pending_resynthesis(project: &Project, commands: &[Command]) -> Vec<PathBuf> {
    commands
        .iter()
        .filter_map(|command| match command {
            Command::LoadGrainSample { channel, sample } => Some((*channel, sample)),
            _ => None,
        })
        .filter(|(channel, _)| {
            project.channel(*channel).is_none_or(|channel| {
                channel
                    .processor()
                    .is_some_and(|config| config.processor.as_str() == FILAMENT_ID)
            })
        })
        .filter(|(_, sample)| resynthesis_pending(sample))
        .map(|(_, sample)| sample.clone())
        .collect()
}

pub(super) fn dump(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    shuffle: Option<u64>,
) -> Result<Built, ControlError> {
    validate::channel(project, channel)?;
    validate::pattern(project, pattern)?;
    let edits = dump_slices(project, pattern, channel, shuffle)?;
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
