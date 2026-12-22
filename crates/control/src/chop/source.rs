//! Finds the file, and the part of it, that a request names.

use std::path::{Path, PathBuf};

use studio_core::time::frames_per_tick;
use studio_core::{ChannelId, ChannelKind, ClipSource, EditError, Project, stretched_frames};
use studio_plugin::builtin::{GRAIN_ID, SAMPLER_ID, SLICER_ID, SlicerLoop, sample_file};

use super::types::AudioSourceSpec;
use crate::apply::check_sample_path;
use crate::error::{ControlError, Invalid};

/// Audio a request reads.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct AudioSource {
    pub path: PathBuf,
    /// The part of the file, or `None` for all of it.
    pub window: Option<Window>,
}

/// Frames skipped at the start of a file, and seconds of it played.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Window {
    offset_frames: u64,
    seconds: f64,
}

impl Window {
    /// First frame and the frame after the last, inside `frames`.
    pub(super) fn frames(self, sample_rate: u32, frames: usize) -> (usize, usize) {
        let first = (self.offset_frames as usize).min(frames);
        let length = (self.seconds * f64::from(sample_rate)).round() as usize;
        (first, first.saturating_add(length).min(frames))
    }
}

pub(super) fn resolve(
    project: &Project,
    spec: &AudioSourceSpec,
) -> Result<AudioSource, ControlError> {
    let source = match spec {
        AudioSourceSpec::File { path } => AudioSource {
            path: path.clone(),
            window: None,
        },
        AudioSourceSpec::Channel { channel } => AudioSource {
            path: channel_file(project, *channel)?,
            window: None,
        },
        AudioSourceSpec::Clip { clip: id } => {
            let clip = project.clip(*id).ok_or(EditError::ClipNotFound(*id))?;
            let ClipSource::Audio {
                channel,
                offset_frames,
                audio,
            } = clip.source
            else {
                return Err(Invalid::NotAudioClip(id.0).into());
            };
            // One frame a second makes the frames played seconds.
            let per_tick = frames_per_tick(1, project.tempo);
            let seconds = stretched_frames(clip.length, per_tick, audio.time_ratio(project.tempo));
            AudioSource {
                path: channel_file(project, channel)?,
                window: Some(Window {
                    offset_frames,
                    seconds,
                }),
            }
        }
    };
    check_sample_path(&source.path)?;
    Ok(source)
}

/// The audio file a channel plays.
fn channel_file(project: &Project, id: ChannelId) -> Result<PathBuf, ControlError> {
    let channel = project.channel(id).ok_or(EditError::ChannelNotFound(id))?;
    let sample = match &channel.kind {
        ChannelKind::Sampler { sample, .. } => *sample,
        ChannelKind::AudioClip { sample } => Some(*sample),
        ChannelKind::Instrument { processor } => {
            let blob = &processor.state.blob;
            let file = match processor.processor.as_str() {
                SLICER_ID => SlicerLoop::from_blob(blob).and_then(|layout| layout.file()),
                SAMPLER_ID | GRAIN_ID if !blob.0.is_empty() => sample_file(blob),
                _ => None,
            };
            return Ok(file.ok_or(Invalid::NoAudio(id.0))?);
        }
        ChannelKind::Layer { .. } => None,
    };
    Ok(sample
        .and_then(|sample| project.sample(sample))
        .map(|sample| sample.path.clone())
        .ok_or(Invalid::NoAudio(id.0))?)
}

/// The file name without its extension, for a channel name.
pub(super) fn stem(path: &Path) -> String {
    path.file_stem()
        .map(|stem| stem.to_string_lossy().into_owned())
        .unwrap_or_default()
}
