//! Pointing a clip or channel at another audio file.

use std::path::{Path, PathBuf};

use studio_plugin::StateBlob;
use studio_plugin::builtin::{GRAIN_ID, SAMPLER_ID, sample_blob, sample_file};

use super::build::unique_name;
use super::types::{ChannelField, Edit};
use crate::error::EditError;
use crate::ids::{ChannelId, ClipId, SampleId};
use crate::project::{Channel, ChannelKind, Clip, ClipSource, ProcessorKey, Project, SampleRef};
use crate::time::{Tick, frames_per_tick};

/// What plays an audio file: one audio clip, or a channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SampleTarget {
    /// One audio clip in the playlist.
    Clip(ClipId),
    /// A sampler, Sampler, Grain Cloud or audio clip channel. An audio clip
    /// channel changes every clip it plays.
    Channel(ChannelId),
}

/// The file a target is pointed at.
#[derive(Debug, Clone, Copy)]
pub struct SampleSource<'a> {
    /// The audio file.
    pub path: &'a Path,
    /// Frames per channel.
    pub frames: usize,
    /// Frames per second.
    pub sample_rate: u32,
}

/// The channel of an audio clip.
fn clip_channel(project: &Project, id: ClipId) -> Result<ChannelId, EditError> {
    match project.clip(id).ok_or(EditError::ClipNotFound(id))?.source {
        ClipSource::Audio { channel, .. } => Ok(channel),
        _ => Err(EditError::NotAudio(id)),
    }
}

fn channel_of(project: &Project, target: SampleTarget) -> Result<&Channel, EditError> {
    let id = match target {
        SampleTarget::Clip(clip) => clip_channel(project, clip)?,
        SampleTarget::Channel(channel) => channel,
    };
    project.channel(id).ok_or(EditError::ChannelNotFound(id))
}

/// The audio file `target` plays now. A Sampler on its built-in sound has
/// none.
pub fn target_sample(project: &Project, target: SampleTarget) -> Result<PathBuf, EditError> {
    let channel = channel_of(project, target)?;
    let path = match &channel.kind {
        ChannelKind::Sampler {
            sample: Some(sample),
            ..
        }
        | ChannelKind::AudioClip { sample } => project
            .sample(*sample)
            .map(|sample| StateBlob(sample.path.to_string_lossy().into_owned().into_bytes()))
            .and_then(|blob| sample_file(&blob)),
        ChannelKind::Instrument { processor } if plays_file(processor.processor.as_str()) => {
            sample_file(&processor.state.blob)
        }
        _ => None,
    };
    path.ok_or(EditError::NoSample(channel.id))
}

fn plays_file(processor: &str) -> bool {
    [SAMPLER_ID, GRAIN_ID].contains(&processor)
}

/// Points `target` at `source`, keeping its other settings. A clip whose
/// channel plays other clips too gets a copy of the channel, so they keep
/// their sound. Clips that ran past the end of the new audio are cut to it.
/// Only ids are allocated; apply the edits as one batch.
pub fn replace_sample(
    project: &mut Project,
    target: SampleTarget,
    source: SampleSource<'_>,
) -> Result<Vec<Edit>, EditError> {
    let channel = channel_of(project, target)?.clone();
    let mut edits = Vec::new();
    match &channel.kind {
        ChannelKind::Sampler { root_key, .. } => {
            let kind = ChannelKind::Sampler {
                sample: Some(pool_id(project, source.path, &mut edits)),
                root_key: *root_key,
            };
            edits.push(Edit::SetChannel {
                id: channel.id,
                field: ChannelField::Kind(kind),
            });
        }
        ChannelKind::Instrument { processor } if plays_file(processor.processor.as_str()) => {
            let mut config = processor.clone();
            config.state.blob = sample_blob(source.path);
            edits.push(Edit::SetProcessor {
                target: ProcessorKey::Channel(channel.id),
                config,
            });
        }
        ChannelKind::AudioClip { .. } => {
            let sample = pool_id(project, source.path, &mut edits);
            replace_clip_sample(project, target, channel, sample, source, &mut edits);
        }
        _ => return Err(EditError::NoSample(channel.id)),
    }
    Ok(edits)
}

/// The pool id of `path`, adding an `AddSample` edit when the pool has none.
fn pool_id(project: &mut Project, path: &Path, edits: &mut Vec<Edit>) -> SampleId {
    if let Some(known) = project.samples.iter().find(|sample| sample.path == path) {
        return known.id;
    }
    let id = project.allocate_sample_id();
    edits.push(Edit::AddSample {
        sample: SampleRef {
            id,
            path: path.to_path_buf(),
            relative_path: None,
        },
    });
    id
}

fn replace_clip_sample(
    project: &mut Project,
    target: SampleTarget,
    channel: Channel,
    sample: SampleId,
    source: SampleSource<'_>,
    edits: &mut Vec<Edit>,
) {
    let plays = |clip: &Clip| matches!(clip.source, ClipSource::Audio { channel: id, .. } if id == channel.id);
    let (changed, others): (Vec<Clip>, Vec<Clip>) = project
        .playlist
        .clips
        .iter()
        .copied()
        .filter(plays)
        .partition(|clip| match target {
            SampleTarget::Clip(id) => clip.id == id,
            SampleTarget::Channel(_) => true,
        });
    let kind = ChannelKind::AudioClip { sample };
    let played_by = if others.is_empty() {
        edits.push(Edit::SetChannel {
            id: channel.id,
            field: ChannelField::Kind(kind),
        });
        channel.id
    } else {
        let id = project.allocate_channel_id();
        let index = project
            .channel_index(channel.id)
            .map_or(project.channels.len(), |index| index + 1);
        let name = unique_name(
            &channel.name,
            project.channels.iter().map(|channel| channel.name.as_str()),
        );
        edits.push(Edit::AddChannel {
            channel: Channel {
                id,
                name,
                kind,
                ..channel
            },
            index,
        });
        id
    };
    let clips: Vec<Clip> = changed
        .into_iter()
        .filter_map(|clip| {
            let fitted = fit_clip(project, clip, played_by, source);
            (fitted != clip).then_some(fitted)
        })
        .collect();
    if !clips.is_empty() {
        edits.push(Edit::ReplaceClips { clips });
    }
}

/// `clip` on `channel`, starting at 0 when its offset is past the end of
/// the audio and no longer than the audio left.
fn fit_clip(
    project: &Project,
    mut clip: Clip,
    channel: ChannelId,
    source: SampleSource<'_>,
) -> Clip {
    let ClipSource::Audio {
        offset_frames,
        audio,
        ..
    } = clip.source
    else {
        return clip;
    };
    let frames = source.frames as u64;
    let offset_frames = if offset_frames < frames {
        offset_frames
    } else {
        0
    };
    let left = (frames - offset_frames) as f64 * audio.time_ratio(project.tempo);
    let ticks = (left / frames_per_tick(source.sample_rate, project.tempo)).ceil();
    clip.length = clip.length.min(Tick((ticks as u64).max(1)));
    clip.source = ClipSource::Audio {
        channel,
        offset_frames,
        audio,
    };
    clip
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::apply;
    use crate::ids::PlaylistTrackId;
    use crate::project::Channel;

    const RATE: u32 = 48_000;

    /// An absolute path on every system: on Windows it gets a drive, as the
    /// Sampler stores it.
    fn new_file() -> PathBuf {
        std::path::absolute("/b.wav").unwrap()
    }

    fn audio_clip(id: u64, track: PlaylistTrackId, channel: ChannelId, offset_frames: u64) -> Clip {
        Clip {
            id: ClipId(id),
            track,
            start: Tick(id * 1000),
            length: Tick(384),
            source: ClipSource::Audio {
                channel,
                offset_frames,
                audio: Default::default(),
            },
            muted: false,
        }
    }

    /// One audio channel playing `/a.wav` in clips 501 and 502.
    fn project() -> (Project, ChannelId) {
        let mut project = Project::new_default();
        let sample = project.allocate_sample_id();
        project.samples.push(SampleRef {
            id: sample,
            path: "/a.wav".into(),
            relative_path: None,
        });
        let id = project.allocate_channel_id();
        let mut channel = Channel::sampler(id, "Vox");
        channel.kind = ChannelKind::AudioClip { sample };
        channel.pan = 0.3;
        project.channels.push(channel);
        let track = project.playlist.tracks[0].id;
        project.playlist.clips = vec![
            audio_clip(501, track, id, 0),
            audio_clip(502, track, id, 40_000),
        ];
        (project, id)
    }

    fn replace(project: &mut Project, target: SampleTarget, frames: usize) {
        let source = SampleSource {
            path: &new_file(),
            frames,
            sample_rate: RATE,
        };
        for edit in replace_sample(project, target, source).unwrap() {
            apply(project, edit).unwrap();
        }
    }

    fn plays(project: &Project, clip: u64) -> PathBuf {
        target_sample(project, SampleTarget::Clip(ClipId(clip))).unwrap()
    }

    #[test]
    fn a_clip_on_a_shared_channel_gets_its_own() {
        let (mut project, channel) = project();
        replace(&mut project, SampleTarget::Clip(ClipId(501)), 480_000);
        assert_eq!(plays(&project, 501), new_file());
        assert_eq!(plays(&project, 502), Path::new("/a.wav"));
        let copy = clip_channel(&project, ClipId(501)).unwrap();
        assert_ne!(copy, channel);
        assert_eq!(project.channel(copy).unwrap().pan, 0.3);
        assert_eq!(project.clip(ClipId(501)).unwrap().length, Tick(384));

        // Alone on its channel now, so no other copy is made.
        let count = project.channels.len();
        replace(&mut project, SampleTarget::Clip(ClipId(501)), 480_000);
        assert_eq!(project.channels.len(), count);
    }

    #[test]
    fn a_channel_changes_every_clip_and_cuts_them_to_the_audio() {
        let (mut project, channel) = project();
        // Half a beat of audio; clip 502 starts past its end.
        let frames = (frames_per_tick(RATE, project.tempo) * 48.0) as usize;
        replace(&mut project, SampleTarget::Channel(channel), frames);
        for id in [501, 502] {
            let clip = *project.clip(ClipId(id)).unwrap();
            assert_eq!(plays(&project, id), new_file());
            assert_eq!(clip.length, Tick(48));
            assert!(
                matches!(
                    clip.source,
                    ClipSource::Audio {
                        offset_frames: 0,
                        ..
                    }
                ),
                "{clip:?}"
            );
        }
    }

    #[test]
    fn samplers_keep_their_settings_and_others_are_refused() {
        let (mut project, _) = project();
        let id = project.allocate_channel_id();
        let mut channel = Channel::sampler(id, "Kick");
        channel.kind = ChannelKind::Sampler {
            sample: None,
            root_key: 48,
        };
        project.channels.push(channel);
        let target = SampleTarget::Channel(id);
        assert_eq!(
            target_sample(&project, target),
            Err(EditError::NoSample(id))
        );
        replace(&mut project, target, 100);
        assert_eq!(target_sample(&project, target).unwrap(), new_file());
        assert!(matches!(
            project.channel(id).unwrap().kind,
            ChannelKind::Sampler { root_key: 48, .. }
        ));

        for (processor, plays) in [(SAMPLER_ID, true), ("openstudio.prism", false)] {
            let mut config =
                studio_plugin::ProcessorConfig::new(studio_plugin::ProcessorId::new(processor));
            config
                .state
                .set_param(studio_plugin::ParamId(1), Some(0.25));
            let params = config.state.params.clone();
            apply(
                &mut project,
                Edit::SetChannel {
                    id,
                    field: ChannelField::Kind(ChannelKind::Instrument { processor: config }),
                },
            )
            .unwrap();
            let source = SampleSource {
                path: &new_file(),
                frames: 1,
                sample_rate: RATE,
            };
            if !plays {
                let refused = replace_sample(&mut project, target, source);
                assert_eq!(refused, Err(EditError::NoSample(id)));
                continue;
            }
            replace(&mut project, target, 1);
            assert_eq!(target_sample(&project, target).unwrap(), new_file());
            let kept = project.channel(id).unwrap().processor().unwrap();
            assert_eq!(kept.state.params, params);
        }
    }
}
