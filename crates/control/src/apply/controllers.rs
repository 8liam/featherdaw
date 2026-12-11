//! Peak controller commands.

use studio_core::{
    AutomationTarget, ControllerField, ControllerId, Edit, EditError, MixerTrackIndex,
    PEAK_CONTROLLER_NAME, PEAK_TENSION_RANGE, PEAK_TIME_RANGE_MS, PEAK_VOLUME_RANGE,
    PeakController, Project,
};

use super::automation::check_target;
use super::types::Built;
use super::validate;
use crate::command::PeakControllerSetting;
use crate::error::{ControlError, Invalid};
use crate::model::AutomationTargetSpec;
use crate::view::Response;

/// Knob range of the base setting.
const BASE_RANGE: (f32, f32) = (0.0, 1.0);

fn in_range(name: &'static str, value: f32, (min, max): (f32, f32)) -> Result<f32, Invalid> {
    if value.is_finite() && (min..=max).contains(&value) {
        Ok(value)
    } else {
        Err(Invalid::PeakSetting {
            name,
            value,
            min,
            max,
        })
    }
}

fn controller(project: &Project, id: ControllerId) -> Result<&PeakController, ControlError> {
    project
        .controller(id)
        .ok_or_else(|| EditError::ControllerNotFound(id).into())
}

fn targets_field(id: ControllerId, targets: Vec<AutomationTarget>) -> Built {
    Built::done(vec![Edit::SetController {
        id,
        field: ControllerField::Targets(targets),
    }])
}

pub(super) fn create(
    project: &mut Project,
    source: MixerTrackIndex,
    name: Option<String>,
    targets: Vec<AutomationTargetSpec>,
) -> Result<Built, ControlError> {
    validate::mixer_track(project, source)?;
    let mut linked: Vec<AutomationTarget> = Vec::with_capacity(targets.len());
    for spec in targets {
        let target = AutomationTarget::from(spec);
        check_target(project, target)?;
        if !linked.contains(&target) {
            linked.push(target);
        }
    }
    let name = name
        .map(|name| name.trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| {
            format!(
                "{PEAK_CONTROLLER_NAME} {}",
                project.controllers.len().saturating_add(1)
            )
        });
    let id = project.allocate_controller_id();
    let mut controller = PeakController::new(id, name, source);
    controller.targets = linked;
    let edits = vec![Edit::AddController {
        controller,
        index: project.controllers.len(),
    }];
    Ok(Built::new(
        edits,
        Response::PeakControllerCreated { controller: id },
    ))
}

pub(super) fn set(
    project: &Project,
    id: ControllerId,
    setting: PeakControllerSetting,
) -> Result<Built, ControlError> {
    controller(project, id)?;
    let field = match setting {
        PeakControllerSetting::Name(name) => ControllerField::Name(name.trim().to_owned()),
        PeakControllerSetting::Source(source) => {
            validate::mixer_track(project, source)?;
            ControllerField::Source(source)
        }
        PeakControllerSetting::Base(value) => {
            ControllerField::Base(in_range("base", value, BASE_RANGE)?)
        }
        PeakControllerSetting::Volume(value) => {
            ControllerField::Volume(in_range("volume", value, PEAK_VOLUME_RANGE)?)
        }
        PeakControllerSetting::Tension(value) => {
            ControllerField::Tension(in_range("tension", value, PEAK_TENSION_RANGE)?)
        }
        PeakControllerSetting::AttackMs(value) => {
            ControllerField::AttackMs(in_range("attack_ms", value, PEAK_TIME_RANGE_MS)?)
        }
        PeakControllerSetting::ReleaseMs(value) => {
            ControllerField::ReleaseMs(in_range("release_ms", value, PEAK_TIME_RANGE_MS)?)
        }
    };
    Ok(Built::done(vec![Edit::SetController { id, field }]))
}

pub(super) fn link(
    project: &Project,
    id: ControllerId,
    target: AutomationTargetSpec,
) -> Result<Built, ControlError> {
    let target = AutomationTarget::from(target);
    check_target(project, target)?;
    let mut targets = controller(project, id)?.targets.clone();
    if targets.contains(&target) {
        return Ok(Built::done(Vec::new()));
    }
    targets.push(target);
    Ok(targets_field(id, targets))
}

pub(super) fn unlink(
    project: &Project,
    id: ControllerId,
    target: AutomationTargetSpec,
) -> Result<Built, ControlError> {
    let target = AutomationTarget::from(target);
    let mut targets = controller(project, id)?.targets.clone();
    let before = targets.len();
    targets.retain(|linked| *linked != target);
    if targets.len() == before {
        return Ok(Built::done(Vec::new()));
    }
    Ok(targets_field(id, targets))
}

pub(super) fn delete(project: &Project, id: ControllerId) -> Result<Built, ControlError> {
    controller(project, id)?;
    Ok(Built::done(vec![Edit::RemoveController { id }]))
}
