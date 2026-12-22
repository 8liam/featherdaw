//! Mixer track, send, effect and processor parameter commands.

use std::path::Path;
use studio_core::{
    Edit, EditError, EffectField, EffectSlot, EffectSlotId, MixerSend, MixerTrackField,
    MixerTrackIndex, ProcessorKey, Project,
};

use studio_plugin::builtin::{
    CONVOLVER_ID, CONVOLVER_IMPULSE_PARAM, IMPULSE_FILE, ImpulseSettings, SLACKLINE_ID,
    STRETCH_RANGE, STUTTER_ID, STUTTER_PATTERNS, StutterPatterns,
    slackline::{self, Lane, SlacklineBank},
    stutter_curve_problem,
};
use studio_plugin::{ParamId, ProcessorConfig, ProcessorId, ProcessorState, StateBlob};

use super::sampler::{conversion, owner_config};
use super::samples::check_sample_path;
use super::types::Built;
use super::validate;
use crate::command::{EffectSetting, MixerSetting};
use crate::error::{ControlError, Invalid};
use crate::model::ProcessorOwner;
use crate::view::Response;

pub(super) fn set_track(
    project: &Project,
    index: MixerTrackIndex,
    setting: MixerSetting,
) -> Result<Built, ControlError> {
    validate::mixer_track(project, index)?;
    let field = match setting {
        MixerSetting::Name(name) => MixerTrackField::Name(name),
        MixerSetting::Color(color) => MixerTrackField::Color(color),
        MixerSetting::Volume(volume) => MixerTrackField::Volume(validate::mixer_volume(volume)?),
        MixerSetting::Pan(pan) => MixerTrackField::Pan(validate::pan(pan)?),
        MixerSetting::Muted(muted) => MixerTrackField::Muted(muted),
        MixerSetting::Solo(solo) => MixerTrackField::Solo(solo),
        MixerSetting::RouteTo(_) if index == MixerTrackIndex::MASTER => {
            return Err(Invalid::MasterOutput.into());
        }
        MixerSetting::RouteTo(to) => {
            validate::mixer_track(project, to)?;
            MixerTrackField::RouteTo(to)
        }
        MixerSetting::PhaseInverted(on) => MixerTrackField::PhaseInverted(on),
        MixerSetting::SwapStereo(on) => MixerTrackField::SwapStereo(on),
        MixerSetting::StereoSeparation(width) => {
            MixerTrackField::StereoSeparation(validate::separation(width)?)
        }
        MixerSetting::EffectsBypassed(on) => MixerTrackField::EffectsBypassed(on),
        MixerSetting::Armed(_)
        | MixerSetting::Input(_)
        | MixerSetting::Monitor(_)
        | MixerSetting::RecordWet(_)
            if index == MixerTrackIndex::MASTER =>
        {
            return Err(Invalid::MasterRecording.into());
        }
        MixerSetting::Armed(on) => MixerTrackField::Armed(on),
        MixerSetting::Input(pair) => {
            if let Some(pair) = pair
                && usize::from(pair) >= studio_core::MAX_MONITOR_CHANNELS / 2
            {
                return Err(Invalid::InputPair(pair).into());
            }
            MixerTrackField::Input(pair)
        }
        MixerSetting::Monitor(mode) => MixerTrackField::Monitor(mode.into()),
        MixerSetting::RecordWet(on) => MixerTrackField::RecordWet(on),
        MixerSetting::Icon(icon) => MixerTrackField::Icon(icon.into()),
    };
    Ok(Built::done(vec![Edit::SetMixerTrack { index, field }]))
}

pub(super) fn set_send(
    project: &Project,
    index: MixerTrackIndex,
    to: MixerTrackIndex,
    level: f32,
    sidechain: Option<bool>,
) -> Result<Built, ControlError> {
    let level = validate::send_level(level)?;
    validate::mixer_track(project, to)?;
    if index == MixerTrackIndex::MASTER {
        return Err(Invalid::MasterOutput.into());
    }
    if index == to {
        return Err(Invalid::SendToSelf(to.0).into());
    }
    let strip = project
        .mixer_track(index)
        .ok_or(EditError::MixerTrackOutOfRange(index))?;
    // Leaving the flag out keeps the current kind of send.
    let sidechain = sidechain
        .or_else(|| strip.send(to).map(|send| send.sidechain))
        .unwrap_or(false);
    let mut sends: Vec<MixerSend> = strip
        .sends
        .iter()
        .filter(|send| send.to != to)
        .copied()
        .collect();
    if level > 0.0 {
        sends.push(MixerSend {
            to,
            level,
            sidechain,
        });
    }
    Ok(Built::done(vec![Edit::SetMixerSends { index, sends }]))
}

pub(super) fn add_effect(
    project: &mut Project,
    track: MixerTrackIndex,
    processor: String,
    index: Option<usize>,
) -> Result<Built, ControlError> {
    let strip = project
        .mixer_track(track)
        .ok_or(EditError::MixerTrackOutOfRange(track))?;
    let len = strip.effects.len();
    let index = match index {
        None => len,
        Some(index) if index <= len => index,
        Some(index) => return Err(Invalid::EffectIndex(index, len).into()),
    };
    let id = project.allocate_effect_slot_id();
    let slot = EffectSlot::new(
        id,
        ProcessorConfig {
            processor: ProcessorId::new(processor),
            state: ProcessorState::default(),
            sandbox: None,
        },
    );
    let edits = vec![Edit::AddEffect { track, slot, index }];
    Ok(Built::new(edits, Response::EffectAdded { slot: id }))
}

pub(super) fn remove_effect(project: &Project, id: EffectSlotId) -> Result<Built, ControlError> {
    project.effect(id).ok_or(EditError::EffectNotFound(id))?;
    Ok(Built::done(vec![Edit::RemoveEffect { id }]))
}

pub(super) fn set_effect(
    project: &Project,
    id: EffectSlotId,
    setting: EffectSetting,
) -> Result<Built, ControlError> {
    project.effect(id).ok_or(EditError::EffectNotFound(id))?;
    let field = match setting {
        EffectSetting::Enabled(enabled) => EffectField::Enabled(enabled),
        EffectSetting::Mix(mix) => EffectField::Mix(validate::mix(mix)?),
        EffectSetting::Name(name) => {
            let name = name.trim();
            EffectField::Name((!name.is_empty()).then(|| name.to_owned()))
        }
    };
    Ok(Built::done(vec![Edit::SetEffect { id, field }]))
}

pub(super) fn move_effect(
    project: &Project,
    id: EffectSlotId,
    index: usize,
) -> Result<Built, ControlError> {
    let track = project
        .mixer
        .tracks
        .iter()
        .find(|track| track.effects.iter().any(|slot| slot.id == id))
        .ok_or(EditError::EffectNotFound(id))?;
    if index >= track.effects.len() {
        return Err(Invalid::EffectIndex(index, track.effects.len()).into());
    }
    Ok(Built::done(vec![Edit::MoveEffect { id, to: index }]))
}

pub(super) fn replace_effect(
    project: &Project,
    id: EffectSlotId,
    processor: String,
) -> Result<Built, ControlError> {
    project.effect(id).ok_or(EditError::EffectNotFound(id))?;
    Ok(Built::done(vec![Edit::SetProcessor {
        target: ProcessorKey::Effect(id),
        config: ProcessorConfig {
            processor: ProcessorId::new(processor),
            state: ProcessorState::default(),
            sandbox: None,
        },
    }]))
}

/// Clears mute and solo on every track that has either set.
pub(super) fn unmute_all(project: &Project) -> Built {
    Built::done(project.mixer.unmute_all_edits())
}

pub(super) fn set_param(
    project: &Project,
    owner: ProcessorOwner,
    param: u32,
    value: Option<f64>,
) -> Result<Built, ControlError> {
    let target = ProcessorKey::from(owner);
    owner_config(project, target).ok_or(EditError::NoProcessor(target))?;
    if value.is_some_and(|value| !value.is_finite()) {
        return Err(Invalid::NonFinite.into());
    }
    let mut edits: Vec<Edit> = conversion(project, target).into_iter().collect();
    edits.push(Edit::SetProcessorParam {
        target,
        param: ParamId(param),
        value,
    });
    Ok(Built::done(edits))
}

pub(super) fn set_impulse(
    project: &Project,
    id: EffectSlotId,
    file: Option<&Path>,
    stretch: Option<f64>,
) -> Result<Built, ControlError> {
    let config = impulse_config(project, id, file, stretch)?;
    Ok(Built::done(vec![Edit::SetProcessor {
        target: ProcessorKey::Effect(id),
        config,
    }]))
}

/// The convolver config an effect slot gets from a new impulse file, a new
/// stretch, or both. Other parameters keep their values.
pub(crate) fn impulse_config(
    project: &Project,
    id: EffectSlotId,
    file: Option<&Path>,
    stretch: Option<f64>,
) -> Result<ProcessorConfig, ControlError> {
    let current = &project
        .effect(id)
        .ok_or(EditError::EffectNotFound(id))?
        .processor;
    if current.processor.as_str() != CONVOLVER_ID {
        return Err(Invalid::NotAConvolver(current.processor.as_str().to_owned()).into());
    }
    if file.is_none() && stretch.is_none() {
        return Err(Invalid::NoImpulseChange.into());
    }
    // A blob the convolver cannot read is replaced, as the convolver would.
    let mut settings = ImpulseSettings::from_blob(&current.state.blob).unwrap_or_default();
    let mut state = current.state.clone();
    if let Some(stretch) = stretch {
        if !(STRETCH_RANGE.0..=STRETCH_RANGE.1).contains(&stretch) {
            return Err(Invalid::Stretch(stretch).into());
        }
        settings.stretch = stretch;
    }
    if let Some(file) = file {
        check_sample_path(file)?;
        settings.file = Some(file.to_path_buf());
        state.set_param(ParamId(CONVOLVER_IMPULSE_PARAM), Some(IMPULSE_FILE as f64));
    }
    state.blob = settings.to_blob();
    Ok(ProcessorConfig {
        processor: current.processor.clone(),
        state,
        sandbox: None,
    })
}

/// Replaces the curves given for one pattern of a Reelcut slot or one slot
/// number of Slackline's two banks. Every other curve and every parameter
/// keeps its value.
pub(super) fn set_stutter_pattern(
    project: &Project,
    id: EffectSlotId,
    pattern: u8,
    volume: Option<Vec<Vec<f32>>>,
    time: Option<Vec<Vec<f32>>>,
) -> Result<Built, ControlError> {
    let current = &project
        .effect(id)
        .ok_or(EditError::EffectNotFound(id))?
        .processor;
    let (patterns, draw): (usize, DrawCurves) = match current.processor.as_str() {
        STUTTER_ID => (STUTTER_PATTERNS, draw_stutter),
        SLACKLINE_ID => (slackline::SLOT_COUNT, draw_slackline),
        other => return Err(Invalid::NotAStutter(other.to_owned()).into()),
    };
    let index = usize::from(pattern)
        .checked_sub(1)
        .filter(|index| *index < patterns)
        .ok_or(Invalid::StutterPattern {
            pattern,
            max: patterns,
        })?;
    if volume.is_none() && time.is_none() {
        return Err(Invalid::NoStutterChange.into());
    }
    let mut state = current.state.clone();
    state.blob = draw(&current.state.blob, index, volume, time)?;
    Ok(Built::done(vec![Edit::SetProcessor {
        target: ProcessorKey::Effect(id),
        config: ProcessorConfig {
            processor: current.processor.clone(),
            state,
            sandbox: None,
        },
    }]))
}

/// Draws the given volume and time curves over slot `index` of a saved bank.
type DrawCurves = fn(
    &StateBlob,
    usize,
    Option<Vec<Vec<f32>>>,
    Option<Vec<Vec<f32>>>,
) -> Result<StateBlob, Invalid>;

/// `points` as arrays of `N` numbers, with `rest` for those left out, or the
/// curve's fault. `problem` checks the values.
fn curve_points<const N: usize>(
    lane: &'static str,
    points: Vec<Vec<f32>>,
    rest: [f32; N],
    shape: &str,
    problem: fn(&[[f32; N]]) -> Option<String>,
) -> Result<Vec<[f32; N]>, Invalid> {
    let fault = |problem| Invalid::StutterCurve { lane, problem };
    let points = points
        .into_iter()
        .map(|given| {
            if !(2..=N).contains(&given.len()) {
                return Err(fault(format!("a point is {shape}, got {given:?}")));
            }
            let mut point = rest;
            point[..given.len()].copy_from_slice(&given);
            Ok(point)
        })
        .collect::<Result<Vec<_>, _>>()?;
    problem(&points).map_or(Ok(points), |problem| Err(fault(problem)))
}

fn draw_stutter(
    blob: &StateBlob,
    index: usize,
    volume: Option<Vec<Vec<f32>>>,
    time: Option<Vec<Vec<f32>>>,
) -> Result<StateBlob, Invalid> {
    let curve = |lane, points: Option<_>| {
        points
            .map(|points| curve_points(lane, points, [0.0; 2], "[x, y]", stutter_curve_problem))
            .transpose()
    };
    let (volume, time) = (curve("volume", volume)?, curve("time", time)?);
    // A blob Reelcut cannot read is replaced by the factory bank, as Reelcut
    // would refuse it.
    let mut bank = StutterPatterns::from_blob(blob).unwrap_or_default();
    bank.set(index, volume, time);
    Ok(bank.to_blob())
}

fn draw_slackline(
    blob: &StateBlob,
    index: usize,
    volume: Option<Vec<Vec<f32>>>,
    time: Option<Vec<Vec<f32>>>,
) -> Result<StateBlob, Invalid> {
    let mut bank = SlacklineBank::from_blob(blob).unwrap_or_default();
    for (name, lane, points) in [("volume", Lane::Volume, volume), ("time", Lane::Time, time)] {
        if let Some(points) = points {
            let shape = "[x, y] or [x, y, tension]";
            let points = curve_points(name, points, [0.0; 3], shape, slackline::curve_problem)?;
            bank.set(lane, index, points);
        }
    }
    Ok(bank.to_blob())
}
