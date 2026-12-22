//! Channel rack commands: clone, move, fill steps and free mixer routing.

use studio_core::rack::{
    FillEvery, StepTransform, channel_groups, clone_channels, fill_steps_on, free_track_routes,
    rename_channel_group, transform_steps,
};
use studio_core::{ChannelField, ChannelId, ChannelKind, Edit, EditError, PatternId, Project};

use super::types::Built;
use super::validate;
use crate::command::StepOpSpec;
use crate::config::DEFAULT_VELOCITY;
use crate::error::{ControlError, Invalid};
use crate::view::Response;

pub(super) fn clone(project: &mut Project, id: ChannelId) -> Result<Built, ControlError> {
    let sample = match validate::channel(project, id)?.kind {
        ChannelKind::Sampler { sample, .. } => sample,
        ChannelKind::AudioClip { sample } => Some(sample),
        ChannelKind::Instrument { .. } | ChannelKind::Layer { .. } => None,
    };
    let (edits, cloned) = clone_channels(project, &[id])?;
    let channel = cloned
        .first()
        .copied()
        .ok_or(EditError::ChannelNotFound(id))?;
    Ok(Built::new(
        edits,
        Response::ChannelAdded { channel, sample },
    ))
}

pub(super) fn move_to(
    project: &Project,
    id: ChannelId,
    index: usize,
) -> Result<Built, ControlError> {
    validate::channel(project, id)?;
    if index >= project.channels.len() {
        return Err(Invalid::RackPosition(index).into());
    }
    Ok(Built::done(vec![Edit::MoveChannel { id, to: index }]))
}

pub(super) fn fill(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    every: u32,
    offset: u32,
    velocity: Option<f32>,
    key: Option<u8>,
) -> Result<Built, ControlError> {
    let key = key.map(validate::key).transpose()?;
    let spacing = FillEvery::new(every).ok_or(Invalid::ZeroFillSpacing)?;
    if offset >= every {
        return Err(Invalid::FillOffset { offset, every }.into());
    }
    let velocity = validate::velocity(velocity.unwrap_or(DEFAULT_VELOCITY))?;
    validate::channel(project, channel)?;
    validate::pattern(project, pattern)?;
    let edits = fill_steps_on(project, pattern, channel, spacing, offset, velocity, key)?;
    Ok(steps_built(edits))
}

pub(super) fn transform(
    project: &mut Project,
    pattern: PatternId,
    channel: ChannelId,
    op: StepOpSpec,
    key: Option<u8>,
) -> Result<Built, ControlError> {
    let key = key.map(validate::key).transpose()?;
    let transform = match op {
        StepOpSpec::Shift { by } => StepTransform::Shift(by),
        StepOpSpec::Reverse => StepTransform::Reverse,
        StepOpSpec::Randomize {
            seed,
            density,
            velocity,
        } => StepTransform::Randomize {
            seed,
            density: validate::step_density(
                density.unwrap_or(studio_core::DEFAULT_RANDOM_STEP_DENSITY),
            )?,
            velocity: validate::velocity(velocity.unwrap_or(DEFAULT_VELOCITY))?,
        },
    };
    validate::channel(project, channel)?;
    validate::pattern(project, pattern)?;
    let edits = transform_steps(project, pattern, channel, transform, key)?;
    Ok(steps_built(edits))
}

/// Renames a filter group on every channel in it; no name deletes it.
pub(super) fn rename_group(
    project: &Project,
    group: &str,
    name: Option<String>,
) -> Result<Built, ControlError> {
    let name = match name {
        Some(name) => Some(validate::channel_group(Some(name))?.ok_or(Invalid::ChannelGroup)?),
        None => None,
    };
    let groups = channel_groups(project);
    if !groups.contains(&group) {
        return Err(Invalid::NoChannelGroup {
            group: group.to_owned(),
            groups: groups.join(", "),
        }
        .into());
    }
    Ok(Built::done(rename_channel_group(
        project,
        group,
        name.as_deref(),
    )))
}

/// The edits with a response naming the steps they add and how many they
/// remove.
fn steps_built(edits: Vec<Edit>) -> Built {
    let mut added = Vec::new();
    let mut removed = 0;
    for edit in &edits {
        match edit {
            Edit::AddNotes { notes, .. } => added.extend(notes.iter().map(|note| note.id)),
            Edit::RemoveNotes { ids, .. } => removed += ids.len(),
            _ => {}
        }
    }
    Built::new(edits, Response::StepsSet { added, removed })
}

pub(super) fn assign_free_track(
    project: &Project,
    channel: ChannelId,
) -> Result<Built, ControlError> {
    validate::channel(project, channel)?;
    let routes = free_track_routes(project, &[channel])?;
    let Some(&(channel, track)) = routes.first() else {
        return Err(EditError::NoFreeMixerTrack.into());
    };
    let edits = vec![Edit::SetChannel {
        id: channel,
        field: ChannelField::MixerTrack(track),
    }];
    Ok(Built::new(
        edits,
        Response::MixerTrackAssigned { channel, track },
    ))
}
