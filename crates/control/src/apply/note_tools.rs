//! `transform_notes`: piano roll tools run on one lane.

use studio_core::{
    ChannelId, FlipAxis, HumanizeAmount, KEYS_PER_OCTAVE, NOTE_ARP_OCTAVES_MAX,
    NOTE_FINE_PITCH_MAX, Note, NoteDirection, NoteFilter, NoteOp, PERCENT_MAX, Parity, PatternId,
    Project, QuantizeParts, Scale, ScaleKind, Tick, filter_notes, note_change_edits,
    transform_notes,
};

use super::notes::{lane_notes, tick_range};
use super::types::Built;
use super::validate;
use crate::command::{
    FlipAxisSpec, NoteDirectionSpec, NoteFilterSpec, NoteSelection, NoteTool, ParitySpec,
    QuantizePartsSpec, ScaleSpec,
};
use crate::config::{MAX_CHOP_LENGTHS, MIN_CHOP_PIECE};
use crate::error::{ControlError, Invalid};
use crate::view::Response;

pub(super) fn transform(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    selection: NoteSelection,
    filter: NoteFilterSpec,
    tool: &NoteTool,
) -> Result<Built, ControlError> {
    let op = op(tool)?;
    let lane = lane_notes(project, pattern, channel)?;
    let selected: Vec<Note> = match selection {
        NoteSelection::All => lane.clone(),
        NoteSelection::Range { start, end } => {
            let range = tick_range(start, end)?;
            lane.iter()
                .filter(|note| range.contains(&note.start))
                .copied()
                .collect()
        }
        NoteSelection::Ids { ids } => lane
            .iter()
            .filter(|note| ids.contains(&note.id))
            .copied()
            .collect(),
    };
    let targets = filter_notes(&selected, &self::filter(filter)?);
    let changes = transform_notes(&lane, &targets, &op);
    let changed = changes.replaced.len();
    let removed = changes.removed.len();
    let edits = note_change_edits(pattern, channel, changes, || project.allocate_note_id());
    let added = edits
        .iter()
        .filter_map(|edit| match edit {
            studio_core::Edit::AddNotes { notes, .. } => Some(notes.iter().map(|note| note.id)),
            _ => None,
        })
        .flatten()
        .collect();
    let response = Response::NotesTransformed {
        changed,
        added,
        removed,
    };
    Ok(Built::new(edits, response))
}

fn range<T: Into<f64> + PartialOrd + Copy>(
    name: &'static str,
    value: T,
    min: T,
    max: T,
) -> Result<T, Invalid> {
    let wide: f64 = value.into();
    if wide.is_finite() && value >= min && value <= max {
        Ok(value)
    } else {
        Err(Invalid::NoteTool {
            name,
            value: wide,
            min: min.into(),
            max: max.into(),
        })
    }
}

fn percent(name: &'static str, value: u8) -> Result<u8, Invalid> {
    range(name, value, 0, PERCENT_MAX)
}

fn ticks(name: &'static str, value: Tick, min: u64) -> Result<Tick, Invalid> {
    if value.0 >= min {
        Ok(value)
    } else {
        Err(Invalid::NoteTool {
            name,
            value: value.0 as f64,
            min: min as f64,
            max: u64::MAX as f64,
        })
    }
}

fn key_range(keys: Option<[u8; 2]>) -> Result<Option<(u8, u8)>, Invalid> {
    keys.map(|[low, high]| Ok((validate::key(low)?, validate::key(high)?)))
        .transpose()
}

fn velocity_range(velocity: Option<[f32; 2]>) -> Result<Option<(f32, f32)>, Invalid> {
    velocity
        .map(|[low, high]| Ok((validate::velocity(low)?, validate::velocity(high)?)))
        .transpose()
}

fn filter(spec: NoteFilterSpec) -> Result<NoteFilter, Invalid> {
    Ok(NoteFilter {
        keys: key_range(spec.keys)?,
        velocity: velocity_range(spec.velocity)?,
        parity: spec.parity.map(|parity| match parity {
            ParitySpec::Odd => Parity::Odd,
            ParitySpec::Even => Parity::Even,
        }),
    })
}

fn direction(spec: NoteDirectionSpec) -> NoteDirection {
    match spec {
        NoteDirectionSpec::Up => NoteDirection::Up,
        NoteDirectionSpec::Down => NoteDirection::Down,
        NoteDirectionSpec::UpDown => NoteDirection::UpDown,
        NoteDirectionSpec::DownUp => NoteDirection::DownUp,
    }
}

/// The core scale for `spec`.
pub(crate) fn scale_kind(spec: ScaleSpec) -> ScaleKind {
    match spec {
        ScaleSpec::Chromatic => ScaleKind::Chromatic,
        ScaleSpec::Major => ScaleKind::Major,
        ScaleSpec::Minor => ScaleKind::Minor,
        ScaleSpec::Dorian => ScaleKind::Dorian,
        ScaleSpec::PentatonicMajor => ScaleKind::PentatonicMajor,
        ScaleSpec::PentatonicMinor => ScaleKind::PentatonicMinor,
        ScaleSpec::HarmonicMinor => ScaleKind::HarmonicMinor,
    }
}

/// The checked core transform for `tool`.
fn op(tool: &NoteTool) -> Result<NoteOp, Invalid> {
    Ok(match tool {
        NoteTool::Quantize {
            grid,
            parts,
            strength,
            swing,
        } => NoteOp::Quantize {
            grid: ticks("grid", *grid, MIN_CHOP_PIECE)?,
            parts: match parts {
                QuantizePartsSpec::Start => QuantizeParts::Start,
                QuantizePartsSpec::End => QuantizeParts::End,
                QuantizePartsSpec::Length => QuantizeParts::Length,
                QuantizePartsSpec::StartEnd => QuantizeParts::StartEnd,
            },
            strength: percent("strength", *strength)?,
            swing: percent("swing", *swing)?,
        },
        NoteTool::Humanize {
            timing,
            velocity,
            pan,
            fine_pitch,
            seed,
        } => NoteOp::Humanize {
            amount: HumanizeAmount {
                timing: *timing,
                velocity: range("velocity", *velocity, 0.0, 1.0)?,
                pan: range("pan", *pan, 0.0, 1.0)?,
                fine_pitch: range("fine_pitch", *fine_pitch, 0.0, NOTE_FINE_PITCH_MAX)?,
            },
            seed: *seed,
        },
        NoteTool::Chop { lengths } => {
            validate::count(lengths.len(), MAX_CHOP_LENGTHS)?;
            NoteOp::Chop {
                lengths: lengths
                    .iter()
                    .enumerate()
                    .map(|(index, length)| {
                        ticks("length", *length, MIN_CHOP_PIECE)
                            .map_err(|error| error.at("lengths", index))
                    })
                    .collect::<Result<_, _>>()?,
            }
        }
        NoteTool::Glue => NoteOp::Glue,
        NoteTool::Strum {
            time,
            tension,
            velocity,
            direction: spec,
        } => NoteOp::Strum {
            time: *time,
            tension: validate::tension(*tension)?,
            velocity: range("velocity", *velocity, -1.0, 1.0)?,
            direction: direction(*spec),
        },
        NoteTool::Arpeggiate {
            step,
            gate,
            direction: spec,
            octaves,
        } => NoteOp::Arpeggiate {
            step: ticks("step", *step, 1)?,
            gate: range("gate", *gate, 1, PERCENT_MAX)?,
            direction: direction(*spec),
            octaves: range("octaves", *octaves, 1, NOTE_ARP_OCTAVES_MAX)?,
        },
        NoteTool::Legato => NoteOp::Legato,
        NoteTool::Flip { axis } => NoteOp::Flip {
            axis: match axis {
                FlipAxisSpec::Time => FlipAxis::Time,
                FlipAxisSpec::Pitch => FlipAxis::Pitch,
            },
        },
        NoteTool::SnapToScale { root, scale } => NoteOp::SnapToScale {
            scale: Scale {
                root: range("root", *root, 0, KEYS_PER_OCTAVE - 1)?,
                kind: scale_kind(*scale),
            },
        },
        NoteTool::Limit { keys, velocity } => NoteOp::Limit {
            keys: key_range(*keys)?,
            velocity: velocity_range(*velocity)?,
        },
    })
}
