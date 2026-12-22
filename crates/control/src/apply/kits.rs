//! Loop Slicer, Drum Pads and Grain Cloud commands: load and cut a loop, set
//! a pad, grain or resynthesis sample and dump slices to the piano roll.

use std::path::{Path, PathBuf};

use studio_core::kits::{
    ChopOrder, ChopPattern, ChopRoll, dump_slices, load_pad_sample, load_slicer_loop,
    set_slice_starts, write_chops,
};
use studio_core::{
    ChannelId, Edit, EditError, Pattern, PatternId, PatternLength, ProcessorKey, Project, Tick,
    ticks_per_bar, ticks_per_step,
};
use studio_plugin::builtin::{
    FILAMENT_ID, GRAIN_ID, SLICER_ID, SlicerLoop, check_resynthesis, is_picture,
    resynthesis_pending, sample_blob, set_resynthesis,
};

use super::config::SAMPLE_READERS;
use super::config::chops::*;
use super::samples::check_sample_path;
use super::types::Built;
use super::validate;
use crate::chop::{Cut, cut_file, marker_frames};
use crate::command::{ChopOrderSpec, ChopPatternSpec, ChopRollSpec, Command, SliceSpec};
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
            let cut = match (sample, &loaded) {
                (Some(sample), _) => cut_file(project, sample, slicing)?,
                (None, Some(loaded)) => {
                    let path = loaded
                        .file()
                        .ok_or_else(|| Invalid::SamplePath(PathBuf::from(&loaded.path)))?;
                    cut_file(project, &path, slicing)?
                }
                (None, None) => return Err(EditError::NoSlices(channel).into()),
            };
            let Cut {
                sample_rate,
                frames,
                spans,
                bpm,
            } = cut;
            let spans: Vec<_> = spans.iter().map(|span| (span.start, span.end)).collect();
            // The saved path is kept as is, so a pack reference stays one.
            let mut layout =
                SlicerLoop::new(sample.unwrap_or(Path::new("")), sample_rate, frames, &[])
                    .with_spans(&spans);
            if let (None, Some(loaded)) = (sample, loaded) {
                layout.path = loaded.path;
            }
            let edit = load_slicer_loop(project, channel, &layout)?;
            (layout, bpm, edit)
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

/// Writes a rhythm of slices, into a new pattern when none is named.
pub(super) fn chop_pattern(
    project: &mut Project,
    spec: &ChopPatternSpec,
) -> Result<Built, ControlError> {
    validate::channel(project, spec.channel)?;
    let slices = project
        .channel(spec.channel)
        .and_then(|channel| channel.processor())
        .and_then(|config| SlicerLoop::from_blob(&config.state.blob))
        .map_or(1, |layout| layout.starts.len());
    let order = order(&spec.order)?;
    let (hits, end) = rhythm(project, spec, slices)?;
    let pitches = spec
        .pitches
        .iter()
        .map(|pitch| validate::slice_setting(PITCHES, *pitch, SEMITONES_RANGE))
        .collect::<Result<_, _>>()?;
    let rolls = spec
        .rolls
        .iter()
        .enumerate()
        .map(|(index, one)| roll(one, hits.len()).map_err(|error| error.at(ROLLS, index)))
        .collect::<Result<_, _>>()?;
    let chops = ChopPattern {
        order,
        hits,
        end,
        pitches,
        rolls,
    };
    let mut edits = Vec::new();
    let pattern = match spec.pattern {
        Some(pattern) => {
            validate::pattern(project, pattern)?;
            pattern
        }
        None => {
            let id = project.allocate_pattern_id();
            let index = project.patterns.len();
            let mut pattern = Pattern::numbered(id, index + 1);
            pattern.length = PatternLength::Steps(steps(end));
            edits.push(Edit::AddPattern { pattern, index });
            id
        }
    };
    let written = write_chops(project, pattern, spec.channel, &chops)?;
    edits.extend(written.edits);
    Ok(Built::new(
        edits,
        Response::ChopsWritten {
            pattern,
            slices: written.slices,
            notes: written.notes,
            length: end,
        },
    ))
}

/// Starts of the hits, and where the last one ends.
fn rhythm(
    project: &Project,
    spec: &ChopPatternSpec,
    slices: usize,
) -> Result<(Vec<Tick>, Tick), Invalid> {
    if spec.rhythm.is_empty() {
        let grid = spec.grid.unwrap_or(DEFAULT_GRID);
        if grid == Tick::ZERO {
            return Err(Invalid::ZeroLength);
        }
        let count = match &spec.order {
            ChopOrderSpec::Sequence { slices } => slices.len(),
            ChopOrderSpec::Original | ChopOrderSpec::Random { .. } => slices,
        };
        let end = spec
            .length
            .unwrap_or(Tick(grid.0.saturating_mul(count as u64)));
        validate::length(end)?;
        validate::count(end.0.div_ceil(grid.0) as usize, MAX_HITS)?;
        return Ok(((0..end.0).step_by(grid.0 as usize).map(Tick).collect(), end));
    }
    if spec.grid.is_some() {
        return Err(Invalid::GridAndRhythm);
    }
    validate::count(spec.rhythm.len(), MAX_HITS)?;
    if let Some(pair) = spec.rhythm.windows(2).find(|pair| pair[0] >= pair[1]) {
        return Err(Invalid::RhythmOrder(pair[1].0));
    }
    let last = spec.rhythm.last().copied().unwrap_or_default();
    let bar = ticks_per_bar(project.time_signature).0.max(1);
    let end = spec
        .length
        .unwrap_or(Tick((last.0 / bar).saturating_add(1).saturating_mul(bar)));
    validate::length(end)?;
    if last >= end {
        return Err(Invalid::RhythmOrder(last.0));
    }
    Ok((spec.rhythm.clone(), end))
}

/// Steps that cover `length`.
fn steps(length: Tick) -> u32 {
    u32::try_from(length.0.div_ceil(ticks_per_step().0)).unwrap_or(u32::MAX)
}

fn order(spec: &ChopOrderSpec) -> Result<ChopOrder, Invalid> {
    Ok(match spec {
        ChopOrderSpec::Original => ChopOrder::Original,
        ChopOrderSpec::Sequence { slices } if slices.is_empty() => {
            return Err(Invalid::EmptyOrder);
        }
        ChopOrderSpec::Sequence { slices } => {
            validate::count(slices.len(), MAX_HITS)?;
            ChopOrder::Sequence(slices.clone())
        }
        ChopOrderSpec::Random { seed, roll_chance } => {
            let chance = roll_chance.unwrap_or(0.0);
            validate::slice_setting(ROLL_CHANCE, f64::from(chance), ROLL_CHANCE_RANGE)?;
            ChopOrder::Random {
                seed: *seed,
                roll_chance: chance,
            }
        }
    })
}

fn roll(spec: &ChopRollSpec, hits: usize) -> Result<ChopRoll, Invalid> {
    if spec.hit >= hits {
        return Err(Invalid::NoSuchHit(spec.hit, hits));
    }
    validate::slice_setting(REPEATS, f64::from(spec.repeats), REPEATS_RANGE)?;
    let step = validate::length(spec.step.unwrap_or(ticks_per_step()))?;
    let semitones = spec.semitones.unwrap_or(0.0);
    Ok(ChopRoll {
        hit: spec.hit,
        repeats: spec.repeats,
        step,
        semitones: validate::slice_setting(ROLL_SEMITONES, semitones, SEMITONES_RANGE)?,
    })
}
