//! Internal controller edits. Settings stay in range and targets stay unique.

use crate::config::{
    MAX_PEAK_CONTROLLERS, PEAK_TENSION_RANGE, PEAK_TIME_RANGE_MS, PEAK_VOLUME_RANGE,
};
use crate::controller::{Controller, ControllerKind, PeakSettings, targets_valid};
use crate::edit::types::{ControllerField, Edit};
use crate::error::EditError;
use crate::ids::{ControllerId, MixerTrackIndex};
use crate::project::Project;

use super::util::check_insert_index;

fn position(project: &Project, id: ControllerId) -> Result<usize, EditError> {
    project
        .controller_index(id)
        .ok_or(EditError::ControllerNotFound(id))
}

fn in_range(value: f32, (min, max): (f32, f32)) -> Result<f32, EditError> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(EditError::InvalidController)
    }
}

fn check_source(project: &Project, source: MixerTrackIndex) -> Result<(), EditError> {
    project
        .mixer_track(source)
        .map(|_| ())
        .ok_or(EditError::MixerTrackOutOfRange(source))
}

/// Checks a kind's settings and its source track. Channels are not
/// checked: like automation targets, a controller may outlive its channel
/// and then does nothing, so undo can always restore it.
fn check_kind(project: &Project, kind: &ControllerKind) -> Result<(), EditError> {
    if let ControllerKind::Peak(peak) = kind {
        check_source(project, peak.source)?;
    }
    if kind.is_valid() {
        Ok(())
    } else {
        Err(EditError::InvalidController)
    }
}

fn check(project: &Project, controller: &Controller) -> Result<(), EditError> {
    check_kind(project, &controller.kind)?;
    check_targets(&controller.kind, &controller.targets)
}

fn check_targets(
    kind: &ControllerKind,
    targets: &[crate::controller::TargetLink],
) -> Result<(), EditError> {
    if targets.len() > crate::config::MAX_PEAK_CONTROLLER_TARGETS {
        return Err(EditError::LimitReached);
    }
    if targets_valid(kind.tag(), targets) {
        Ok(())
    } else {
        Err(EditError::InvalidController)
    }
}

pub(super) fn add(
    project: &mut Project,
    controller: Controller,
    index: usize,
) -> Result<Edit, EditError> {
    check_insert_index(index, project.controllers.len())?;
    if project.controllers.len() >= MAX_PEAK_CONTROLLERS {
        return Err(EditError::LimitReached);
    }
    let id = controller.id;
    if project.controller(id).is_some() {
        return Err(EditError::DuplicateId(u64::from(id.0)));
    }
    check(project, &controller)?;
    project.controllers.insert(index, controller);
    Ok(Edit::RemoveController { id })
}

pub(super) fn remove(project: &mut Project, id: ControllerId) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let controller = project.controllers.remove(index);
    Ok(Edit::AddController { controller, index })
}

/// Peak settings of a controller, or an error for other kinds.
fn peak(controller: &mut Controller) -> Result<&mut PeakSettings, EditError> {
    controller.as_peak_mut().ok_or(EditError::InvalidController)
}

pub(super) fn set(
    project: &mut Project,
    id: ControllerId,
    field: ControllerField,
) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let kind = &project.controllers[index].kind;
    let is_peak = matches!(kind, ControllerKind::Peak(_));
    let peak_only = !matches!(
        field,
        ControllerField::Name(_)
            | ControllerField::Targets(_)
            | ControllerField::Lfo(_)
            | ControllerField::Kind(_)
    );
    if peak_only && !is_peak {
        return Err(EditError::InvalidController);
    }
    match &field {
        ControllerField::Name(_) => {}
        ControllerField::Source(source) => check_source(project, *source)?,
        ControllerField::Base(value) => _ = in_range(*value, (0.0, 1.0))?,
        ControllerField::Volume(value) => _ = in_range(*value, PEAK_VOLUME_RANGE)?,
        ControllerField::Tension(value) => _ = in_range(*value, PEAK_TENSION_RANGE)?,
        ControllerField::AttackMs(value) | ControllerField::ReleaseMs(value) => {
            _ = in_range(*value, PEAK_TIME_RANGE_MS)?;
        }
        ControllerField::Targets(targets) => check_targets(kind, targets)?,
        ControllerField::Lfo(lfo) => {
            if kind.lfo().is_none() || !lfo.is_valid() {
                return Err(EditError::InvalidController);
            }
        }
        ControllerField::Kind(new_kind) => {
            check_kind(project, new_kind)?;
            check_targets(new_kind, &project.controllers[index].targets)?;
        }
    }
    let controller = &mut project.controllers[index];
    let previous = match field {
        ControllerField::Name(value) => {
            ControllerField::Name(std::mem::replace(&mut controller.name, value))
        }
        ControllerField::Source(value) => {
            ControllerField::Source(std::mem::replace(&mut peak(controller)?.source, value))
        }
        ControllerField::Base(value) => {
            ControllerField::Base(std::mem::replace(&mut peak(controller)?.base, value))
        }
        ControllerField::Volume(value) => {
            ControllerField::Volume(std::mem::replace(&mut peak(controller)?.volume, value))
        }
        ControllerField::Tension(value) => {
            ControllerField::Tension(std::mem::replace(&mut peak(controller)?.tension, value))
        }
        ControllerField::AttackMs(value) => {
            ControllerField::AttackMs(std::mem::replace(&mut peak(controller)?.attack_ms, value))
        }
        ControllerField::ReleaseMs(value) => {
            ControllerField::ReleaseMs(std::mem::replace(&mut peak(controller)?.release_ms, value))
        }
        ControllerField::Targets(value) => {
            ControllerField::Targets(std::mem::replace(&mut controller.targets, value))
        }
        ControllerField::Lfo(value) => {
            let lfo = controller
                .kind
                .lfo_mut()
                .ok_or(EditError::InvalidController)?;
            ControllerField::Lfo(std::mem::replace(lfo, value))
        }
        ControllerField::Kind(value) => {
            ControllerField::Kind(std::mem::replace(&mut controller.kind, value))
        }
    };
    Ok(Edit::SetController {
        id,
        field: previous,
    })
}
