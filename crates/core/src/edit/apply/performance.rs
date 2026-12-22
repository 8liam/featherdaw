//! Launch slot and performance mode edits. Slots stay sorted by cell.

use crate::edit::types::Edit;
use crate::error::EditError;
use crate::ids::PlaylistTrackId;
use crate::project::{LaunchQuantize, LaunchSlot, Project};

pub(super) fn set_slot(
    project: &mut Project,
    track: PlaylistTrackId,
    scene: u8,
    slot: Option<LaunchSlot>,
) -> Result<Edit, EditError> {
    if project.track(track).is_none() {
        return Err(EditError::TrackNotFound(track));
    }
    if slot.is_some_and(|slot| slot.cell() != (track, scene) || !slot.is_valid(project)) {
        return Err(EditError::InvalidLaunchSlot);
    }
    let slots = &mut project.performance.slots;
    let found = slots.binary_search_by_key(&(track, scene), LaunchSlot::cell);
    let previous = match (found, slot) {
        (Ok(index), Some(slot)) => Some(std::mem::replace(&mut slots[index], slot)),
        (Ok(index), None) => Some(slots.remove(index)),
        (Err(index), Some(slot)) => {
            slots.insert(index, slot);
            None
        }
        (Err(_), None) => None,
    };
    Ok(Edit::SetLaunchSlot {
        track,
        scene,
        slot: previous,
    })
}

pub(super) fn set_mode(project: &mut Project, enabled: bool, quantize: LaunchQuantize) -> Edit {
    let performance = &mut project.performance;
    Edit::SetPerformance {
        enabled: std::mem::replace(&mut performance.enabled, enabled),
        quantize: std::mem::replace(&mut performance.quantize, quantize),
    }
}

/// Clears the slots that match and adds the edits that put them back.
pub(super) fn take_slots(
    project: &mut Project,
    matches: impl Fn(&LaunchSlot) -> bool,
    restore: &mut Vec<Edit>,
) {
    project.performance.slots.retain(|slot| {
        let doomed = matches(slot);
        if doomed {
            restore.push(Edit::SetLaunchSlot {
                track: slot.track,
                scene: slot.scene,
                slot: Some(*slot),
            });
        }
        !doomed
    });
}
