//! Effect slot and processor edits.

use studio_plugin::{ParamId, ProcessorConfig};

use crate::config::MAX_EFFECT_SLOTS;
use crate::edit::types::{Edit, EffectField};
use crate::error::EditError;
use crate::ids::{EffectSlotId, MixerTrackIndex};
use crate::project::{EffectSlot, ProcessorKey, Project};

use super::util::check_insert_index;

fn position(project: &Project, id: EffectSlotId) -> Result<(usize, usize), EditError> {
    project
        .effect_position(id)
        .map(|(track, index)| (usize::from(track.0), index))
        .ok_or(EditError::EffectNotFound(id))
}

fn slot_mut(project: &mut Project, id: EffectSlotId) -> Result<&mut EffectSlot, EditError> {
    let (track, index) = position(project, id)?;
    Ok(&mut project.mixer.tracks[track].effects[index])
}

fn processor_mut(
    project: &mut Project,
    target: ProcessorKey,
) -> Result<&mut ProcessorConfig, EditError> {
    let missing = match target {
        ProcessorKey::Channel(id) if project.channel(id).is_none() => {
            EditError::ChannelNotFound(id)
        }
        ProcessorKey::Effect(id) if project.effect(id).is_none() => EditError::EffectNotFound(id),
        ProcessorKey::Channel(_) | ProcessorKey::Effect(_) => EditError::NoProcessor(target),
    };
    project.processor_mut(target).ok_or(missing)
}

pub(super) fn add(
    project: &mut Project,
    track: MixerTrackIndex,
    slot: EffectSlot,
    index: usize,
) -> Result<Edit, EditError> {
    if project.effect(slot.id).is_some() {
        return Err(EditError::DuplicateId(slot.id.0));
    }
    let strip = project
        .mixer
        .tracks
        .get_mut(usize::from(track.0))
        .ok_or(EditError::MixerTrackOutOfRange(track))?;
    if strip.effects.len() >= MAX_EFFECT_SLOTS {
        return Err(EditError::LimitReached);
    }
    check_insert_index(index, strip.effects.len())?;
    let id = slot.id;
    strip.effects.insert(index, slot);
    Ok(Edit::RemoveEffect { id })
}

pub(super) fn remove(project: &mut Project, id: EffectSlotId) -> Result<Edit, EditError> {
    let (track, index) = position(project, id)?;
    let slot = project.mixer.tracks[track].effects.remove(index);
    Ok(Edit::AddEffect {
        track: MixerTrackIndex(track as u16),
        slot,
        index,
    })
}

pub(super) fn reorder(
    project: &mut Project,
    id: EffectSlotId,
    to: usize,
) -> Result<Edit, EditError> {
    let (track, from) = position(project, id)?;
    let effects = &mut project.mixer.tracks[track].effects;
    if to >= effects.len() {
        return Err(EditError::IndexOutOfRange(to));
    }
    let slot = effects.remove(from);
    effects.insert(to, slot);
    Ok(Edit::MoveEffect { id, to: from })
}

pub(super) fn set(
    project: &mut Project,
    id: EffectSlotId,
    field: EffectField,
) -> Result<Edit, EditError> {
    let slot = slot_mut(project, id)?;
    let previous = match field {
        EffectField::Enabled(value) => {
            EffectField::Enabled(std::mem::replace(&mut slot.enabled, value))
        }
        EffectField::Mix(value) => EffectField::Mix(std::mem::replace(&mut slot.mix, value)),
        EffectField::Name(value) => EffectField::Name(std::mem::replace(&mut slot.name, value)),
    };
    Ok(Edit::SetEffect {
        id,
        field: previous,
    })
}

pub(super) fn set_param(
    project: &mut Project,
    target: ProcessorKey,
    param: ParamId,
    value: Option<f64>,
) -> Result<Edit, EditError> {
    let processor = processor_mut(project, target)?;
    let previous = processor.state.set_param(param, value);
    Ok(Edit::SetProcessorParam {
        target,
        param,
        value: previous,
    })
}

pub(super) fn set_processor(
    project: &mut Project,
    target: ProcessorKey,
    mut config: ProcessorConfig,
) -> Result<Edit, EditError> {
    let processor = processor_mut(project, target)?;
    // Presets and state changes carry no sandbox choice of their own.
    if processor.processor == config.processor {
        config.sandbox = processor.sandbox;
    }
    let previous = std::mem::replace(processor, config);
    Ok(Edit::SetProcessor {
        target,
        config: previous,
    })
}

pub(super) fn set_sandbox(
    project: &mut Project,
    target: ProcessorKey,
    sandbox: Option<bool>,
) -> Result<Edit, EditError> {
    let processor = processor_mut(project, target)?;
    let previous = std::mem::replace(&mut processor.sandbox, sandbox);
    Ok(Edit::SetProcessorSandbox {
        target,
        sandbox: previous,
    })
}
