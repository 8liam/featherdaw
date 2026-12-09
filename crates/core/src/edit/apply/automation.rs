//! Automation envelope edits. Points stay sorted by time.

use crate::automation::{Automation, AutomationPoint};
use crate::config::labels;
use crate::edit::types::{AutomationField, Edit};
use crate::error::EditError;
use crate::ids::AutomationId;
use crate::project::{ClipSource, Project};

use super::util::{check_insert_index, compound};

fn position(project: &Project, id: AutomationId) -> Result<usize, EditError> {
    project
        .automation_index(id)
        .ok_or(EditError::AutomationNotFound(id))
}

/// Sorts by time and keeps values inside 0.0 to 1.0.
fn tidy(points: &mut [AutomationPoint]) {
    points.sort_by_key(|point| point.time);
    for point in points {
        point.value = point.value.clamp(0.0, 1.0);
        point.tension = point.tension.clamp(-1.0, 1.0);
    }
}

pub(super) fn add(
    project: &mut Project,
    mut automation: Automation,
    index: usize,
) -> Result<Edit, EditError> {
    check_insert_index(index, project.automation.len())?;
    let id = automation.id;
    if project.automation(id).is_some() {
        return Err(EditError::DuplicateId(u64::from(id.0)));
    }
    tidy(&mut automation.points);
    project.automation.insert(index, automation);
    Ok(Edit::RemoveAutomation { id })
}

pub(super) fn remove(project: &mut Project, id: AutomationId) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let automation = project.automation.remove(index);
    let mut restore = vec![Edit::AddAutomation { automation, index }];
    let (removed, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut project.playlist.clips)
        .into_iter()
        .partition(|clip| {
            matches!(clip.source, ClipSource::Automation { automation, .. } if automation == id)
        });
    project.playlist.clips = kept;
    if !removed.is_empty() {
        restore.push(Edit::AddClips { clips: removed });
    }
    Ok(compound(labels::REMOVE_AUTOMATION, restore))
}

pub(super) fn set(
    project: &mut Project,
    id: AutomationId,
    field: AutomationField,
) -> Result<Edit, EditError> {
    let index = position(project, id)?;
    let automation = &mut project.automation[index];
    let previous = match field {
        AutomationField::Name(value) => {
            AutomationField::Name(std::mem::replace(&mut automation.name, value))
        }
        AutomationField::Color(value) => {
            AutomationField::Color(std::mem::replace(&mut automation.color, value))
        }
        AutomationField::Target(value) => {
            AutomationField::Target(std::mem::replace(&mut automation.target, value))
        }
        AutomationField::Points(mut value) => {
            tidy(&mut value);
            AutomationField::Points(std::mem::replace(&mut automation.points, value))
        }
    };
    Ok(Edit::SetAutomation {
        id,
        field: previous,
    })
}
