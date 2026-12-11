//! Peak controller edits. Settings stay in range and targets stay unique.

use crate::automation::AutomationTarget;
use crate::config::{
    MAX_PEAK_CONTROLLER_TARGETS, MAX_PEAK_CONTROLLERS, PEAK_TENSION_RANGE, PEAK_TIME_RANGE_MS,
    PEAK_VOLUME_RANGE,
};
use crate::edit::types::{ControllerField, Edit};
use crate::error::EditError;
use crate::ids::{ControllerId, MixerTrackIndex};
use crate::project::{PeakController, Project};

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

fn check_targets(targets: &[AutomationTarget]) -> Result<(), EditError> {
    if targets.len() > MAX_PEAK_CONTROLLER_TARGETS {
        return Err(EditError::LimitReached);
    }
    let repeated = targets
        .iter()
        .enumerate()
        .any(|(index, target)| targets[..index].contains(target));
    if repeated {
        return Err(EditError::InvalidController);
    }
    Ok(())
}

fn check(project: &Project, controller: &PeakController) -> Result<(), EditError> {
    check_source(project, controller.source)?;
    in_range(controller.base, (0.0, 1.0))?;
    in_range(controller.volume, PEAK_VOLUME_RANGE)?;
    in_range(controller.tension, PEAK_TENSION_RANGE)?;
    in_range(controller.attack_ms, PEAK_TIME_RANGE_MS)?;
    in_range(controller.release_ms, PEAK_TIME_RANGE_MS)?;
    check_targets(&controller.targets)
}

pub(super) fn add(
    project: &mut Project,
    controller: PeakController,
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

pub(super) fn set(
    project: &mut Project,
    id: ControllerId,
    field: ControllerField,
) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    match &field {
        ControllerField::Name(_) => {}
        ControllerField::Source(source) => check_source(project, *source)?,
        ControllerField::Base(value) => _ = in_range(*value, (0.0, 1.0))?,
        ControllerField::Volume(value) => _ = in_range(*value, PEAK_VOLUME_RANGE)?,
        ControllerField::Tension(value) => _ = in_range(*value, PEAK_TENSION_RANGE)?,
        ControllerField::AttackMs(value) | ControllerField::ReleaseMs(value) => {
            _ = in_range(*value, PEAK_TIME_RANGE_MS)?;
        }
        ControllerField::Targets(targets) => check_targets(targets)?,
    }
    let controller = &mut project.controllers[index];
    let previous = match field {
        ControllerField::Name(value) => {
            ControllerField::Name(std::mem::replace(&mut controller.name, value))
        }
        ControllerField::Source(value) => {
            ControllerField::Source(std::mem::replace(&mut controller.source, value))
        }
        ControllerField::Base(value) => {
            ControllerField::Base(std::mem::replace(&mut controller.base, value))
        }
        ControllerField::Volume(value) => {
            ControllerField::Volume(std::mem::replace(&mut controller.volume, value))
        }
        ControllerField::Tension(value) => {
            ControllerField::Tension(std::mem::replace(&mut controller.tension, value))
        }
        ControllerField::AttackMs(value) => {
            ControllerField::AttackMs(std::mem::replace(&mut controller.attack_ms, value))
        }
        ControllerField::ReleaseMs(value) => {
            ControllerField::ReleaseMs(std::mem::replace(&mut controller.release_ms, value))
        }
        ControllerField::Targets(value) => {
            ControllerField::Targets(std::mem::replace(&mut controller.targets, value))
        }
    };
    Ok(Edit::SetController {
        id,
        field: previous,
    })
}
