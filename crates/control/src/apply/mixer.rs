//! Mixer track, send, effect and processor parameter commands.

use studio_core::{
    Edit, EditError, EffectField, EffectSlot, EffectSlotId, MixerSend, MixerTrackField,
    MixerTrackIndex, ProcessorKey, Project,
};
use studio_plugin::{ParamId, ProcessorConfig, ProcessorId, ProcessorState};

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
    };
    Ok(Built::done(vec![Edit::SetMixerTrack { index, field }]))
}

pub(super) fn set_send(
    project: &Project,
    index: MixerTrackIndex,
    to: MixerTrackIndex,
    level: f32,
) -> Result<Built, ControlError> {
    let level = validate::send_level(level)?;
    validate::mixer_track(project, to)?;
    let strip = project
        .mixer_track(index)
        .ok_or(EditError::MixerTrackOutOfRange(index))?;
    let mut sends: Vec<MixerSend> = strip
        .sends
        .iter()
        .filter(|send| send.to != to)
        .copied()
        .collect();
    if level > 0.0 {
        sends.push(MixerSend { to, level });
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
    let index = index.unwrap_or(strip.effects.len());
    let id = project.allocate_effect_slot_id();
    let slot = EffectSlot::new(
        id,
        ProcessorConfig {
            processor: ProcessorId::new(processor),
            state: ProcessorState::default(),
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
        },
    }]))
}

/// Clears mute and solo on every track that has either set.
pub(super) fn unmute_all(project: &Project) -> Built {
    let edits = project
        .mixer
        .tracks
        .iter()
        .enumerate()
        .flat_map(|(index, track)| {
            let index = MixerTrackIndex(index as u16);
            let muted = track.muted.then_some(MixerTrackField::Muted(false));
            let solo = track.solo.then_some(MixerTrackField::Solo(false));
            muted
                .into_iter()
                .chain(solo)
                .map(move |field| Edit::SetMixerTrack { index, field })
        })
        .collect();
    Built::done(edits)
}

pub(super) fn set_param(
    project: &Project,
    owner: ProcessorOwner,
    param: u32,
    value: Option<f64>,
) -> Result<Built, ControlError> {
    let target = ProcessorKey::from(owner);
    project
        .processor(target)
        .ok_or(EditError::NoProcessor(target))?;
    if value.is_some_and(|value| !value.is_finite()) {
        return Err(Invalid::NonFinite.into());
    }
    Ok(Built::done(vec![Edit::SetProcessorParam {
        target,
        param: ParamId(param),
        value,
    }]))
}
