//! Channel commands.

use std::path::Path;

use studio_core::rack::{steps_per_bar, steps_per_signature_beat};
use studio_core::{
    Channel, ChannelField, ChannelId, ChannelKind, DEFAULT_ROOT_KEY, Edit, MixerTrackIndex,
    ProcessorKey, Project,
};
use studio_plugin::builtin::{
    ATLAS_ID, ATLAS_LAYERS, AtlasPatch, AtlasState, GRAIN_ID, SAMPLER_ID, check_atlas_patch,
    check_wavetable, imports_wavetables, sample_blob, set_wavetable,
};
use studio_plugin::{PluginError, ProcessorConfig, ProcessorId, builtin_name};

use super::presets;
use super::samples::{check_patch_path, check_sample_path, sample_for};
use super::types::Built;
use super::validate;
use crate::command::{
    AtlasLayerSpec, AtlasPatchSpec, ChannelSetting, PresetSpec, PrismWavetableSpec,
};
use crate::config::LAYER_NAME;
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
    preset: Option<&PresetSpec>,
) -> Result<Built, ControlError> {
    let route = mixer_track.unwrap_or(MixerTrackIndex::MASTER);
    validate::mixer_track(project, route)?;
    let processor_id = ProcessorId::new(processor.clone());
    let name = name.unwrap_or_else(|| builtin_name(&processor_id).map_or(processor, str::to_owned));
    let config = match preset {
        Some(spec) => presets::config_for(spec, &processor_id)?,
        None => ProcessorConfig::new(processor_id),
    };
    let id = project.allocate_channel_id();
    let mut channel = Channel::instrument(id, name, config);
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

pub(super) fn add_layer(
    project: &mut Project,
    name: Option<String>,
    children: Vec<ChannelId>,
) -> Result<Built, ControlError> {
    let id = project.allocate_channel_id();
    let children = validate::layer_children(project, id, children)?;
    let channel = Channel::layer(id, name.unwrap_or_else(|| LAYER_NAME.to_owned()), children);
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
    let channel = validate::channel(project, id)?;
    let current = channel.kind.clone();
    let mut voice = channel.voice;
    let voice_setting = matches!(
        setting,
        ChannelSetting::Cut(_)
            | ChannelSetting::CutBy(_)
            | ChannelSetting::CutItself(_)
            | ChannelSetting::Mono(_)
            | ChannelSetting::Porta(_)
            | ChannelSetting::SlideMs(_)
            | ChannelSetting::SwingMix(_)
            | ChannelSetting::TimeShift(_)
            | ChannelSetting::Arp(_)
    );
    if voice_setting && matches!(current, ChannelKind::Layer { .. }) {
        return Err(Invalid::LayerVoice.into());
    }
    let mut edits = Vec::new();
    let field = match setting {
        ChannelSetting::Name(name) => ChannelField::Name(name),
        ChannelSetting::Color(color) => ChannelField::Color(color),
        ChannelSetting::Icon(icon) => ChannelField::Icon(icon.into()),
        ChannelSetting::MuteLocked(locked) => ChannelField::MuteLocked(locked),
        ChannelSetting::LoopSteps(steps) => ChannelField::LoopSteps(validate::loop_steps(steps)?),
        ChannelSetting::LoopBars(bars) => loop_units(bars, steps_per_bar(project.time_signature))?,
        ChannelSetting::LoopBeats(beats) => {
            loop_units(beats, steps_per_signature_beat(project.time_signature))?
        }
        ChannelSetting::Group(group) => ChannelField::Group(validate::channel_group(group)?),
        ChannelSetting::Volume(volume) => ChannelField::Volume(validate::channel_volume(volume)?),
        ChannelSetting::Pan(pan) => ChannelField::Pan(validate::pan(pan)?),
        ChannelSetting::Muted(muted) => ChannelField::Muted(muted),
        ChannelSetting::MixerTrack(track) => {
            validate::mixer_track(project, track)?;
            ChannelField::MixerTrack(track)
        }
        ChannelSetting::Sample(path) => {
            let root_key = match current {
                ChannelKind::Sampler { root_key, .. } => root_key,
                ChannelKind::Instrument { processor } => {
                    return instrument_sample(id, processor, &path);
                }
                _ => return Err(Invalid::NotASampler.into()),
            };
            let sample = sample_for(project, &path, &mut edits)?;
            ChannelField::Kind(ChannelKind::Sampler {
                sample: Some(sample),
                root_key,
            })
        }
        ChannelSetting::AtlasLayer(spec) => {
            return atlas_layer(id, &current, spec);
        }
        ChannelSetting::PrismWavetable(spec) => {
            return prism_wavetable(id, &current, spec);
        }
        ChannelSetting::Cut(group) => {
            voice.cut = validate::cut_group("cut", group)?;
            ChannelField::Voice(voice)
        }
        ChannelSetting::CutBy(group) => {
            voice.cut_by = validate::cut_group("cut_by", group)?;
            ChannelField::Voice(voice)
        }
        ChannelSetting::CutItself(on) => {
            voice = project
                .cut_itself_voice(id, on)
                .ok_or(Invalid::NoFreeCutGroup)?;
            ChannelField::Voice(voice)
        }
        ChannelSetting::Mono(mono) => {
            voice.mono = mono;
            ChannelField::Voice(voice)
        }
        ChannelSetting::Porta(porta) => {
            voice.porta = porta;
            ChannelField::Voice(voice)
        }
        ChannelSetting::SlideMs(ms) => {
            voice.slide_ms = validate::slide_ms(ms)?;
            ChannelField::Voice(voice)
        }
        ChannelSetting::SwingMix(mix) => {
            voice.swing_mix = validate::swing_mix(mix)?;
            ChannelField::Voice(voice)
        }
        ChannelSetting::TimeShift(shift) => {
            voice.time_shift = validate::time_shift(shift)?;
            ChannelField::Voice(voice)
        }
        ChannelSetting::Arp(spec) => {
            voice.arp = validate::arp(voice.arp, spec)?;
            ChannelField::Voice(voice)
        }
        ChannelSetting::NoteTarget(track) => {
            if !matches!(current, ChannelKind::Instrument { .. }) {
                return Err(Invalid::NoteTargetNeedsInstrument.into());
            }
            if let Some(track) = track {
                validate::mixer_track(project, track)?;
            }
            voice.note_target = track;
            ChannelField::Voice(voice)
        }
        ChannelSetting::LayerChildren(children) => {
            if !matches!(current, ChannelKind::Layer { .. }) {
                return Err(Invalid::NotALayer.into());
            }
            ChannelField::Kind(ChannelKind::Layer {
                children: validate::layer_children(project, id, children)?,
            })
        }
        ChannelSetting::RootKey(key) => {
            let ChannelKind::Sampler { sample, .. } = current else {
                return Err(Invalid::RootKeyNeedsSampler.into());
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

/// A loop `count` units of `unit` steps long.
fn loop_units(count: u32, unit: u32) -> Result<ChannelField, Invalid> {
    let steps = validate::loop_steps(Some(count.saturating_mul(unit)))?;
    Ok(ChannelField::LoopSteps(steps))
}

pub(super) fn delete(project: &Project, id: ChannelId) -> Result<Built, ControlError> {
    validate::channel(project, id)?;
    Ok(Built::done(vec![Edit::RemoveChannel { id }]))
}

/// Loads `path` into the Sampler or Grain Cloud instrument of channel `id`,
/// which keep their file in the plugin state.
fn instrument_sample(
    id: ChannelId,
    mut config: ProcessorConfig,
    path: &Path,
) -> Result<Built, ControlError> {
    if ![SAMPLER_ID, GRAIN_ID].contains(&config.processor.as_str()) {
        return Err(Invalid::NotASampler.into());
    }
    check_sample_path(path)?;
    config.state.blob = sample_blob(path);
    Ok(Built::done(vec![Edit::SetProcessor {
        target: ProcessorKey::Channel(id),
        config,
    }]))
}

/// Points one layer of an Atlas channel at a new patch, keeping its
/// parameters. The patch is checked here so a bad file fails the command
/// instead of the engine rebuild.
fn atlas_layer(
    id: ChannelId,
    current: &ChannelKind,
    AtlasLayerSpec { layer, patch }: AtlasLayerSpec,
) -> Result<Built, ControlError> {
    let ChannelKind::Instrument { processor } = current else {
        return Err(Invalid::NotAtlas.into());
    };
    if processor.processor.as_str() != ATLAS_ID {
        return Err(Invalid::NotAtlas.into());
    }
    let slot = usize::from(layer);
    if slot >= ATLAS_LAYERS {
        return Err(Invalid::AtlasLayer(layer).into());
    }
    let patch = match patch {
        None => None,
        Some(AtlasPatchSpec::Builtin { name }) => Some(AtlasPatch::Builtin { name }),
        Some(AtlasPatchSpec::File { path, preset }) => {
            check_patch_path(&path)?;
            Some(AtlasPatch::File {
                path,
                preset: preset.unwrap_or(0),
            })
        }
    };
    if let Some(patch) = &patch {
        check_atlas_patch(patch).map_err(|error| Invalid::Patch(reason(error)))?;
    }
    let mut state = AtlasState::from_blob(&processor.state.blob)
        .map_err(|error| Invalid::Patch(reason(error)))?;
    state.layers[slot] = patch;
    let mut config = processor.clone();
    config.state.blob = state.to_blob();
    Ok(Built::done(vec![Edit::SetProcessor {
        target: ProcessorKey::Channel(id),
        config,
    }]))
}

/// Points one or both oscillators of a Prism or Wavetable at a wavetable file, or clears it,
/// keeping the other parameters. The file is decoded here so a bad one
/// fails the command instead of falling back to the first table.
fn prism_wavetable(
    id: ChannelId,
    current: &ChannelKind,
    PrismWavetableSpec { oscillator, file }: PrismWavetableSpec,
) -> Result<Built, ControlError> {
    let ChannelKind::Instrument { processor } = current else {
        return Err(Invalid::NoWavetables.into());
    };
    if !imports_wavetables(processor.processor.as_str()) {
        return Err(Invalid::NoWavetables.into());
    }
    let reference = match &file {
        Some(path) => {
            if !path.is_absolute() {
                return Err(Invalid::Wavetable(format!(
                    "{}: must be an absolute path",
                    path.display()
                ))
                .into());
            }
            check_wavetable(path).map_err(|error| Invalid::Wavetable(reason(error)))?;
            Some(String::from_utf8_lossy(&sample_blob(path).0).into_owned())
        }
        None => None,
    };
    let mut config = processor.clone();
    set_wavetable(
        processor.processor.as_str(),
        &mut config.state,
        oscillator.index(),
        reference,
    )
    .map_err(|error| Invalid::Wavetable(reason(error)))?;
    Ok(Built::done(vec![Edit::SetProcessor {
        target: ProcessorKey::Channel(id),
        config,
    }]))
}

fn reason(error: PluginError) -> String {
    match error {
        PluginError::CreateFailed { reason, .. } | PluginError::InvalidState { reason, .. } => {
            reason
        }
        other => other.to_string(),
    }
}
