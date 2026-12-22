//! Applies edits and builds their inverses.

mod automation;
mod channels;
mod controllers;
mod effects;
mod notes;
mod patterns;
mod performance;
mod playlist;
mod settings;
mod takes;
mod util;

use crate::error::EditError;
use crate::project::Project;

use super::types::{Edit, EditLabel, MixerTrackField};

/// Applies `edit` and returns the edit that undoes it.
/// On error the project is left as it was.
///
/// Mixer routing is checked once the whole edit is applied, so a batch may
/// pass through a loop on its way to a valid routing.
pub fn apply(project: &mut Project, edit: Edit) -> Result<Edit, EditError> {
    let routing = changes_routing(&edit);
    let inverse = apply_one(project, edit)?;
    if routing && let Err(error) = project.mixer.check_routing() {
        roll_back(project, vec![inverse]);
        return Err(error);
    }
    Ok(inverse)
}

/// Whether `edit` changes where a mixer track's output goes.
fn changes_routing(edit: &Edit) -> bool {
    match edit {
        Edit::SetMixerTrack {
            field: MixerTrackField::RouteTo(_),
            ..
        }
        | Edit::SetMixerSends { .. } => true,
        Edit::Batch { edits, .. } => edits.iter().any(changes_routing),
        _ => false,
    }
}

fn apply_one(project: &mut Project, edit: Edit) -> Result<Edit, EditError> {
    match edit {
        Edit::AddChannel { channel, index } => channels::add(project, channel, index),
        Edit::RemoveChannel { id } => channels::remove(project, id),
        Edit::MoveChannel { id, to } => channels::reorder(project, id, to),
        Edit::SetChannel { id, field } => channels::set(project, id, field),
        Edit::AddPattern { pattern, index } => patterns::add(project, pattern, index),
        Edit::RemovePattern { id } => patterns::remove(project, id),
        Edit::MovePattern { id, to } => patterns::reorder(project, id, to),
        Edit::SetPattern { id, field } => patterns::set(project, id, field),
        Edit::AddNotes {
            pattern,
            channel,
            notes,
        } => notes::add(project, pattern, channel, notes),
        Edit::RemoveNotes {
            pattern,
            channel,
            ids,
        } => notes::remove(project, pattern, channel, ids),
        Edit::ReplaceNotes {
            pattern,
            channel,
            notes,
        } => notes::replace(project, pattern, channel, notes),
        Edit::AddPlaylistTrack { track, index } => playlist::add_track(project, track, index),
        Edit::RemovePlaylistTrack { id } => playlist::remove_track(project, id),
        Edit::SetPlaylistTrack { id, field } => playlist::set_track(project, id, field),
        Edit::AddClips { clips } => playlist::add_clips(project, clips),
        Edit::RemoveClips { ids } => playlist::remove_clips(project, ids),
        Edit::ReplaceClips { clips } => playlist::replace_clips(project, clips),
        Edit::AddMarker { marker } => playlist::add_marker(project, marker),
        Edit::RemoveMarker { id } => playlist::remove_marker(project, id),
        Edit::SetMarker { id, field } => playlist::set_marker(project, id, field),
        Edit::SetLoopRegion { region } => playlist::set_loop_region(project, region),
        Edit::SetLaunchSlot { track, scene, slot } => {
            performance::set_slot(project, track, scene, slot)
        }
        Edit::SetPerformance { enabled, quantize } => {
            Ok(performance::set_mode(project, enabled, quantize))
        }
        Edit::AddAutomation { automation, index } => automation::add(project, automation, index),
        Edit::RemoveAutomation { id } => automation::remove(project, id),
        Edit::SetAutomation { id, field } => automation::set(project, id, field),
        Edit::AddTakeGroup { group, index } => takes::add(project, group, index),
        Edit::RemoveTakeGroup { id } => takes::remove(project, id),
        Edit::SelectTake { group, take } => takes::select(project, group, take),
        Edit::SetMixerTrack { index, field } => settings::set_mixer_track(project, index, field),
        Edit::SetMixerSends { index, sends } => settings::set_mixer_sends(project, index, sends),
        Edit::AddController { controller, index } => controllers::add(project, controller, index),
        Edit::RemoveController { id } => controllers::remove(project, id),
        Edit::SetController { id, field } => controllers::set(project, id, field),
        Edit::AddEffect { track, slot, index } => effects::add(project, track, slot, index),
        Edit::RemoveEffect { id } => effects::remove(project, id),
        Edit::MoveEffect { id, to } => effects::reorder(project, id, to),
        Edit::SetEffect { id, field } => effects::set(project, id, field),
        Edit::SetProcessorParam {
            target,
            param,
            value,
        } => effects::set_param(project, target, param, value),
        Edit::SetProcessor { target, config } => effects::set_processor(project, target, config),
        Edit::SetProcessorSandbox { target, sandbox } => {
            effects::set_sandbox(project, target, sandbox)
        }
        Edit::SetTempo { tempo } => Ok(settings::set_tempo(project, tempo)),
        Edit::SetTimeSignature { signature } => settings::set_time_signature(project, signature),
        Edit::SetMpe { mpe } => settings::set_mpe(project, mpe),
        Edit::SetSwing { swing } => settings::set_swing(project, swing),
        Edit::SetControllerLinks { links } => settings::set_controller_links(project, links),
        Edit::SetProjectInfo { author, info } => {
            Ok(settings::set_project_info(project, author, info))
        }
        Edit::AddSample { sample } => settings::add_sample(project, sample),
        Edit::RemoveSample { id } => settings::remove_sample(project, id),
        Edit::SetPanelLayout { layout } => Ok(settings::set_panel_layout(project, layout)),
        Edit::SetPitchEdit { clip, edit } => Ok(settings::set_pitch_edit(project, clip, edit)),
        Edit::Batch { label, edits } => batch(project, label, edits),
    }
}

fn batch(project: &mut Project, label: EditLabel, edits: Vec<Edit>) -> Result<Edit, EditError> {
    let mut inverses = Vec::with_capacity(edits.len());
    for edit in edits {
        match apply_one(project, edit) {
            Ok(inverse) => inverses.push(inverse),
            Err(error) => {
                roll_back(project, inverses);
                return Err(error);
            }
        }
    }
    inverses.reverse();
    Ok(Edit::Batch {
        label,
        edits: inverses,
    })
}

fn roll_back(project: &mut Project, inverses: Vec<Edit>) {
    for inverse in inverses.into_iter().rev() {
        // The inverse of an edit that just succeeded applies to the same state.
        if let Err(error) = apply_one(project, inverse) {
            tracing::error!(%error, "could not roll back part of a failed edit");
        }
    }
}
