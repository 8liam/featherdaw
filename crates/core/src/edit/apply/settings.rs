//! Mixer, tempo, sample pool and panel layout edits.

use crate::config::SWING_MAX;
use crate::edit::types::{Edit, MixerTrackField};
use crate::error::EditError;
use crate::ids::{ClipId, MixerTrackIndex, SampleId};
use crate::project::{
    ControllerLink, MixerSend, MpeSettings, PanelLayout, PitchEdit, Project, ProjectInfo, SampleRef,
};
use crate::time::{Bpm, TimeSignature};

pub(super) fn set_mixer_track(
    project: &mut Project,
    index: MixerTrackIndex,
    field: MixerTrackField,
) -> Result<Edit, EditError> {
    if let MixerTrackField::RouteTo(target) = field
        && project.mixer_track(target).is_none()
    {
        return Err(EditError::MixerTrackOutOfRange(target));
    }
    let previous = replace_field(project, index, field)?;
    Ok(Edit::SetMixerTrack {
        index,
        field: previous,
    })
}

/// Swaps one field and returns the old value.
fn replace_field(
    project: &mut Project,
    index: MixerTrackIndex,
    field: MixerTrackField,
) -> Result<MixerTrackField, EditError> {
    let track = project
        .mixer
        .tracks
        .get_mut(usize::from(index.0))
        .ok_or(EditError::MixerTrackOutOfRange(index))?;
    Ok(match field {
        MixerTrackField::Name(value) => {
            MixerTrackField::Name(std::mem::replace(&mut track.name, value))
        }
        MixerTrackField::Color(value) => {
            MixerTrackField::Color(std::mem::replace(&mut track.color, value))
        }
        MixerTrackField::Volume(value) => {
            MixerTrackField::Volume(std::mem::replace(&mut track.volume, value))
        }
        MixerTrackField::Pan(value) => {
            MixerTrackField::Pan(std::mem::replace(&mut track.pan, value))
        }
        MixerTrackField::Muted(value) => {
            MixerTrackField::Muted(std::mem::replace(&mut track.muted, value))
        }
        MixerTrackField::Solo(value) => {
            MixerTrackField::Solo(std::mem::replace(&mut track.solo, value))
        }
        MixerTrackField::RouteTo(value) => {
            MixerTrackField::RouteTo(std::mem::replace(&mut track.route_to, value))
        }
        MixerTrackField::PhaseInverted(value) => {
            MixerTrackField::PhaseInverted(std::mem::replace(&mut track.phase_inverted, value))
        }
        MixerTrackField::SwapStereo(value) => {
            MixerTrackField::SwapStereo(std::mem::replace(&mut track.swap_stereo, value))
        }
        MixerTrackField::StereoSeparation(value) => MixerTrackField::StereoSeparation(
            std::mem::replace(&mut track.stereo_separation, value),
        ),
        MixerTrackField::EffectsBypassed(value) => {
            MixerTrackField::EffectsBypassed(std::mem::replace(&mut track.effects_bypassed, value))
        }
        MixerTrackField::Armed(value) => {
            MixerTrackField::Armed(std::mem::replace(&mut track.armed, value))
        }
        MixerTrackField::Input(value) => {
            MixerTrackField::Input(std::mem::replace(&mut track.input, value))
        }
        MixerTrackField::Monitor(value) => {
            MixerTrackField::Monitor(std::mem::replace(&mut track.monitor, value))
        }
        MixerTrackField::RecordWet(value) => {
            MixerTrackField::RecordWet(std::mem::replace(&mut track.record_wet, value))
        }
        MixerTrackField::Icon(value) => {
            MixerTrackField::Icon(std::mem::replace(&mut track.icon, value))
        }
    })
}

pub(super) fn set_mixer_sends(
    project: &mut Project,
    index: MixerTrackIndex,
    mut sends: Vec<MixerSend>,
) -> Result<Edit, EditError> {
    sends.sort_by_key(|send| send.to);
    let track = project
        .mixer
        .tracks
        .get_mut(usize::from(index.0))
        .ok_or(EditError::MixerTrackOutOfRange(index))?;
    let previous = std::mem::replace(&mut track.sends, sends);
    Ok(Edit::SetMixerSends {
        index,
        sends: previous,
    })
}

pub(super) fn set_tempo(project: &mut Project, tempo: Bpm) -> Edit {
    Edit::SetTempo {
        tempo: std::mem::replace(&mut project.tempo, tempo),
    }
}

pub(super) fn set_time_signature(
    project: &mut Project,
    signature: TimeSignature,
) -> Result<Edit, EditError> {
    if !signature.is_valid() {
        return Err(EditError::InvalidTimeSignature);
    }
    Ok(Edit::SetTimeSignature {
        signature: std::mem::replace(&mut project.time_signature, signature),
    })
}

pub(super) fn set_mpe(project: &mut Project, mpe: MpeSettings) -> Result<Edit, EditError> {
    if !mpe.is_valid() {
        return Err(EditError::InvalidMpe);
    }
    Ok(Edit::SetMpe {
        mpe: std::mem::replace(&mut project.mpe, mpe),
    })
}

pub(super) fn set_swing(project: &mut Project, swing: f32) -> Result<Edit, EditError> {
    if !swing.is_finite() || !(0.0..=SWING_MAX).contains(&swing) {
        return Err(EditError::InvalidSwing);
    }
    Ok(Edit::SetSwing {
        swing: std::mem::replace(&mut project.swing, swing),
    })
}

pub(super) fn set_controller_links(
    project: &mut Project,
    links: Vec<ControllerLink>,
) -> Result<Edit, EditError> {
    let unique = links
        .iter()
        .enumerate()
        .all(|(index, link)| links[..index].iter().all(|other| !other.same_control(link)));
    if !links.iter().all(ControllerLink::is_valid) || !unique {
        return Err(EditError::InvalidControllerLink);
    }
    Ok(Edit::SetControllerLinks {
        links: std::mem::replace(&mut project.controller_links, links),
    })
}

pub(super) fn set_project_info(project: &mut Project, author: String, info: ProjectInfo) -> Edit {
    Edit::SetProjectInfo {
        author: std::mem::replace(&mut project.meta.author, author),
        info: std::mem::replace(&mut project.meta.info, info),
    }
}

pub(super) fn add_sample(project: &mut Project, sample: SampleRef) -> Result<Edit, EditError> {
    let id = sample.id;
    if project.sample(id).is_some() {
        return Err(EditError::DuplicateId(id.0));
    }
    let index = project.samples.partition_point(|other| other.id < id);
    project.samples.insert(index, sample);
    Ok(Edit::RemoveSample { id })
}

pub(super) fn remove_sample(project: &mut Project, id: SampleId) -> Result<Edit, EditError> {
    let index = project
        .samples
        .iter()
        .position(|sample| sample.id == id)
        .ok_or(EditError::SampleNotFound(id))?;
    let sample = project.samples.remove(index);
    Ok(Edit::AddSample { sample })
}

pub(super) fn set_panel_layout(project: &mut Project, layout: PanelLayout) -> Edit {
    Edit::SetPanelLayout {
        layout: std::mem::replace(&mut project.panels, layout),
    }
}

/// Entries stay sorted by clip, so an undo puts them back where they were.
pub(super) fn set_pitch_edit(project: &mut Project, clip: ClipId, edit: Option<PitchEdit>) -> Edit {
    let edits = &mut project.pitch_edits;
    let at = edits.partition_point(|saved| saved.clip < clip);
    let known = edits.get(at).is_some_and(|saved| saved.clip == clip);
    let old = known.then(|| edits.remove(at));
    if let Some(edit) = edit {
        edits.insert(at, PitchEdit { clip, ..edit });
    }
    Edit::SetPitchEdit { clip, edit: old }
}
