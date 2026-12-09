//! Applies edits and builds their inverses.

mod automation;
mod channels;
mod effects;
mod notes;
mod patterns;
mod playlist;
mod settings;
mod util;

use crate::error::EditError;
use crate::project::Project;

use super::types::{Edit, EditLabel};

/// Applies `edit` and returns the edit that undoes it.
/// On error the project is left as it was.
pub fn apply(project: &mut Project, edit: Edit) -> Result<Edit, EditError> {
    match edit {
        Edit::AddChannel { channel, index } => channels::add(project, channel, index),
        Edit::RemoveChannel { id } => channels::remove(project, id),
        Edit::MoveChannel { id, to } => channels::reorder(project, id, to),
        Edit::SetChannel { id, field } => channels::set(project, id, field),
        Edit::AddPattern { pattern, index } => patterns::add(project, pattern, index),
        Edit::RemovePattern { id } => patterns::remove(project, id),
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
        Edit::AddAutomation { automation, index } => automation::add(project, automation, index),
        Edit::RemoveAutomation { id } => automation::remove(project, id),
        Edit::SetAutomation { id, field } => automation::set(project, id, field),
        Edit::SetMixerTrack { index, field } => settings::set_mixer_track(project, index, field),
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
        Edit::SetTempo { tempo } => Ok(settings::set_tempo(project, tempo)),
        Edit::SetTimeSignature { signature } => {
            Ok(settings::set_time_signature(project, signature))
        }
        Edit::AddSample { sample } => settings::add_sample(project, sample),
        Edit::RemoveSample { id } => settings::remove_sample(project, id),
        Edit::SetPanelLayout { layout } => Ok(settings::set_panel_layout(project, layout)),
        Edit::Batch { label, edits } => batch(project, label, edits),
    }
}

fn batch(project: &mut Project, label: EditLabel, edits: Vec<Edit>) -> Result<Edit, EditError> {
    let mut inverses = Vec::with_capacity(edits.len());
    for edit in edits {
        match apply(project, edit) {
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
        if let Err(error) = apply(project, inverse) {
            tracing::error!(%error, "could not roll back part of a failed batch");
        }
    }
}
