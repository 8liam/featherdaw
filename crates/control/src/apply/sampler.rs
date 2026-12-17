//! Parameters of sampler channels. A sampler channel (`add_sampler_channel`)
//! plays its file without a processor, so it has no parameters of its own.
//! Reads describe the `openstudio.sampler` it would become, and the first
//! parameter change turns it into that instrument channel, playing the same
//! file at the same root key.

use std::borrow::Cow;

use studio_core::{ChannelField, ChannelKind, Edit, ProcessorKey, Project};
use studio_plugin::builtin::{SAMPLER_ID, sample_blob};
use studio_plugin::{ParamId, ProcessorConfig, ProcessorId};

use super::config::sampler::{FULL_LEVEL, FULL_SUSTAIN, LEVEL, ROOT_KEY, SUSTAIN};

/// The processor of an instrument channel or effect slot, or for a sampler
/// channel with a sample, the `openstudio.sampler` config it converts to.
pub(crate) fn owner_config(
    project: &Project,
    key: ProcessorKey,
) -> Option<Cow<'_, ProcessorConfig>> {
    if let Some(config) = project.processor(key) {
        return Some(Cow::Borrowed(config));
    }
    converted(project, key).map(Cow::Owned)
}

/// The edit that turns a sampler channel into an `openstudio.sampler`
/// instrument channel, when `key` names one with a sample.
pub(super) fn conversion(project: &Project, key: ProcessorKey) -> Option<Edit> {
    let ProcessorKey::Channel(id) = key else {
        return None;
    };
    let processor = converted(project, key)?;
    Some(Edit::SetChannel {
        id,
        field: ChannelField::Kind(ChannelKind::Instrument { processor }),
    })
}

fn converted(project: &Project, key: ProcessorKey) -> Option<ProcessorConfig> {
    let ProcessorKey::Channel(id) = key else {
        return None;
    };
    let ChannelKind::Sampler {
        sample: Some(sample),
        root_key,
    } = project.channel(id)?.kind
    else {
        return None;
    };
    let path = &project.sample(sample)?.path;
    let mut config = ProcessorConfig::new(ProcessorId::new(SAMPLER_ID));
    config.state.blob = sample_blob(path);
    // Full sustain and level keep the sound of the one-shot it replaces.
    for (param, value) in [
        (ROOT_KEY, f64::from(root_key)),
        (SUSTAIN, FULL_SUSTAIN),
        (LEVEL, FULL_LEVEL),
    ] {
        config.state.set_param(ParamId(param), Some(value));
    }
    Some(config)
}
