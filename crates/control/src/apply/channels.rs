//! Channel commands.

use std::path::Path;

use studio_core::{
    Channel, ChannelField, ChannelId, ChannelKind, DEFAULT_ROOT_KEY, Edit, MixerTrackIndex, Project,
};
use studio_plugin::{ProcessorConfig, ProcessorId, ProcessorState};

use super::samples::sample_for;
use super::types::Built;
use super::validate;
use crate::command::ChannelSetting;
use crate::error::{ControlError, Invalid};
use crate::view::Response;

fn file_stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

pub(super) fn add_sampler(
    project: &mut Project,
    name: Option<String>,
    path: &Path,
    mixer_track: Option<MixerTrackIndex>,
    root_key: Option<u8>,
) -> Result<Built, ControlError> {
    let route = mixer_track.unwrap_or(MixerTrackIndex::MASTER);
    validate::mixer_track(project, route)?;
    let root_key = validate::key(root_key.unwrap_or(DEFAULT_ROOT_KEY))?;
    let mut edits = Vec::new();
    let sample = sample_for(project, path, &mut edits)?;
    let id = project.allocate_channel_id();
    let mut channel = Channel::sampler(id, name.unwrap_or_else(|| file_stem(path)));
    channel.kind = ChannelKind::Sampler {
        sample: Some(sample),
        root_key,
    };
    channel.mixer_track = route;
    edits.push(Edit::AddChannel {
        channel,
        index: project.channels.len(),
    });
    let response = Response::ChannelAdded {
        channel: id,
        sample: Some(sample),
    };
    Ok(Built::new(edits, response))
}

pub(super) fn add_instrument(
    project: &mut Project,
    name: Option<String>,
    processor: String,
    mixer_track: Option<MixerTrackIndex>,
) -> Result<Built, ControlError> {
    let route = mixer_track.unwrap_or(MixerTrackIndex::MASTER);
    validate::mixer_track(project, route)?;
    let id = project.allocate_channel_id();
    let config = ProcessorConfig {
        processor: ProcessorId::new(processor.clone()),
        state: ProcessorState::default(),
    };
    let mut channel = Channel::instrument(id, name.unwrap_or(processor), config);
    channel.mixer_track = route;
    let edits = vec![Edit::AddChannel {
        channel,
        index: project.channels.len(),
    }];
    let response = Response::ChannelAdded {
        channel: id,
        sample: None,
    };
    Ok(Built::new(edits, response))
}

pub(super) fn set(
    project: &mut Project,
    id: ChannelId,
    setting: ChannelSetting,
) -> Result<Built, ControlError> {
    let current = validate::channel(project, id)?.kind.clone();
    let mut edits = Vec::new();
    let field = match setting {
        ChannelSetting::Name(name) => ChannelField::Name(name),
        ChannelSetting::Color(color) => ChannelField::Color(color),
        ChannelSetting::Volume(volume) => ChannelField::Volume(validate::channel_volume(volume)?),
        ChannelSetting::Pan(pan) => ChannelField::Pan(validate::pan(pan)?),
        ChannelSetting::Muted(muted) => ChannelField::Muted(muted),
        ChannelSetting::MixerTrack(track) => {
            validate::mixer_track(project, track)?;
            ChannelField::MixerTrack(track)
        }
        ChannelSetting::Sample(path) => {
            let ChannelKind::Sampler { root_key, .. } = current else {
                return Err(Invalid::NotASampler.into());
            };
            let sample = sample_for(project, &path, &mut edits)?;
            ChannelField::Kind(ChannelKind::Sampler {
                sample: Some(sample),
                root_key,
            })
        }
        ChannelSetting::RootKey(key) => {
            let ChannelKind::Sampler { sample, .. } = current else {
                return Err(Invalid::NotASampler.into());
            };
            ChannelField::Kind(ChannelKind::Sampler {
                sample,
                root_key: validate::key(key)?,
            })
        }
    };
    edits.push(Edit::SetChannel { id, field });
    Ok(Built::done(edits))
}

pub(super) fn delete(project: &Project, id: ChannelId) -> Result<Built, ControlError> {
    validate::channel(project, id)?;
    Ok(Built::done(vec![Edit::RemoveChannel { id }]))
}
