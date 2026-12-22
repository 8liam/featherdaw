//! Launch grid commands.

use studio_core::{
    ClipSource, Edit, LaunchContent, LaunchSlot, MAX_LAUNCH_SCENES, PlaylistTrackId, Project, Tick,
};

use super::playlist::audio_channel;
use super::types::Built;
use super::validate;
use crate::error::{ControlError, Invalid};
use crate::model::{LaunchContentSpec, LaunchModeSpec, LaunchQuantizeSpec};

pub(super) fn set_slot(
    project: &mut Project,
    track: PlaylistTrackId,
    scene: u8,
    content: Option<LaunchContentSpec>,
    mode: Option<LaunchModeSpec>,
    key: Option<u8>,
) -> Result<Built, ControlError> {
    validate::track(project, track)?;
    if scene >= MAX_LAUNCH_SCENES {
        return Err(Invalid::Scene(scene).into());
    }
    let key = key.map(validate::key).transpose()?;
    let mut edits = Vec::new();
    let checked = |length: Option<Tick>| length.map(validate::length).transpose();
    let content = match content {
        None => None,
        Some(LaunchContentSpec::Stop) => Some(LaunchContent::Stop),
        Some(LaunchContentSpec::Pattern { pattern, length }) => {
            validate::pattern(project, pattern)?;
            Some(LaunchContent::Clip {
                source: ClipSource::Pattern {
                    pattern,
                    offset: Tick::ZERO,
                },
                length: checked(length)?,
            })
        }
        Some(LaunchContentSpec::Audio { sample, length }) => {
            let length = checked(length)?;
            let (channel, _) = audio_channel(project, &sample, None, &mut edits)?;
            Some(LaunchContent::Clip {
                source: ClipSource::Audio {
                    channel,
                    offset_frames: 0,
                    audio: Default::default(),
                },
                length,
            })
        }
    };
    edits.push(Edit::SetLaunchSlot {
        track,
        scene,
        slot: content.map(|content| LaunchSlot {
            track,
            scene,
            content,
            mode: mode.map(Into::into).unwrap_or_default(),
            key,
        }),
    });
    Ok(Built::done(edits))
}

pub(super) fn set_mode(
    project: &Project,
    enabled: Option<bool>,
    quantize: Option<LaunchQuantizeSpec>,
) -> Built {
    let current = &project.performance;
    Built::done(vec![Edit::SetPerformance {
        enabled: enabled.unwrap_or(current.enabled),
        quantize: quantize.map_or(current.quantize, Into::into),
    }])
}
