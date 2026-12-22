//! Audio clips from imported files and recorded takes.

use std::ops::Range;
use std::path::Path;

use studio_core::time::frames_per_tick;
use studio_core::{
    Channel, ChannelKind, Clip, ClipId, ClipSource, Edit, EditLabel, PlaylistTrackId, SampleId,
    SampleRef, SampleSource, SampleTarget, Tick, replace_sample,
};

use super::ProjectStore;
use crate::error::StateError;

impl ProjectStore {
    /// Builds the sample, channel and clip edits for a decoded file or a take.
    /// The caller supplies an existing track or adds it in the same batch.
    pub fn audio_clip_edits(
        &mut self,
        sample: SampleId,
        path: &Path,
        track: PlaylistTrackId,
        start: Tick,
        frames: usize,
        sample_rate: u32,
    ) -> Vec<Edit> {
        if sample_rate == 0 || frames == 0 {
            return Vec::new();
        }
        let length = audio_length(frames, frames_per_tick(sample_rate, self.project.tempo));
        let mut edits = Vec::new();
        if self.project.sample(sample).is_none() {
            edits.push(Edit::AddSample {
                sample: SampleRef {
                    id: sample,
                    path: path.to_owned(),
                    relative_path: None,
                },
            });
        }
        let index = self.project.channels.len();
        let name = path
            .file_stem()
            .unwrap_or(path.as_os_str())
            .to_string_lossy();
        let mut channel = Channel::sampler(self.allocate_channel_id(), name);
        channel.kind = ChannelKind::AudioClip { sample };
        let clip = Clip {
            id: self.allocate_clip_id(),
            track,
            start,
            length,
            source: ClipSource::Audio {
                channel: channel.id,
                offset_frames: 0,
                audio: Default::default(),
            },
            muted: false,
        };
        edits.extend([
            Edit::AddChannel { channel, index },
            Edit::AddClips { clips: vec![clip] },
        ]);
        edits
    }
}

impl ProjectStore {
    /// Places a file of `frames` frames at `start` as a new audio clip on
    /// the first playlist track with room for it (the first track when none
    /// has), as one undo step labelled `label`. Returns the clip, or `None`
    /// when there is no track or the edit failed.
    pub fn place_audio_file(
        &mut self,
        path: &Path,
        frames: usize,
        sample_rate: u32,
        start: Tick,
        label: &'static str,
        cx: &mut gpui::Context<Self>,
    ) -> Option<ClipId> {
        self.place_audio_part(path, 0..frames, sample_rate, start, label, cx)
    }

    /// Places only the frames `part` of a file, as `place_audio_file` does.
    pub fn place_audio_part(
        &mut self,
        path: &Path,
        part: Range<usize>,
        sample_rate: u32,
        start: Tick,
        label: &'static str,
        cx: &mut gpui::Context<Self>,
    ) -> Option<ClipId> {
        let frames = part.len();
        let length = audio_length(frames, frames_per_tick(sample_rate, self.project.tempo));
        let end = Tick(start.0 + length.0);
        let playlist = &self.project.playlist;
        let free = playlist.tracks.iter().find(|track| {
            !playlist.clips.iter().any(|clip| {
                clip.track == track.id && clip.start < end && start.0 < clip.start.0 + clip.length.0
            })
        });
        let track = free.or(playlist.tracks.first())?.id;
        let sample = self
            .project
            .samples
            .iter()
            .find(|sample| sample.path == path)
            .map(|sample| sample.id);
        let sample = sample.unwrap_or_else(|| self.allocate_sample_id());
        let mut edits = self.audio_clip_edits(sample, path, track, start, frames, sample_rate);
        let clip = edits.iter_mut().find_map(|edit| match edit {
            Edit::AddClips { clips } => clips.first_mut(),
            _ => None,
        })?;
        if let ClipSource::Audio { offset_frames, .. } = &mut clip.source {
            *offset_frames = part.start as u64;
        }
        let clip = clip.id;
        let batch = Edit::Batch {
            label: EditLabel(std::borrow::Cow::Borrowed(label)),
            edits,
        };
        match self.apply(batch, cx) {
            Ok(()) => Some(clip),
            Err(error) => {
                tracing::warn!(%error, "could not place the audio file");
                None
            }
        }
    }
}

impl ProjectStore {
    /// Points a clip or channel at another audio file as one undo step
    /// labelled `label`.
    pub fn replace_sample(
        &mut self,
        target: SampleTarget,
        source: SampleSource<'_>,
        label: &'static str,
        cx: &mut gpui::Context<Self>,
    ) -> Result<(), StateError> {
        let edits = self.plan_with(|project| replace_sample(project, target, source))?;
        let batch = Edit::Batch {
            label: EditLabel(std::borrow::Cow::Borrowed(label)),
            edits,
        };
        self.apply(batch, cx)
    }
}

/// A loop file is rounded to a whole sample and may run a fraction past its last bar.
pub fn audio_length(frames: usize, frames_per_tick: f64) -> Tick {
    Tick((((frames as f64 - 1.0) / frames_per_tick).ceil() as u64).max(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sample_rounded_loop_stays_on_the_bar() {
        let scale = frames_per_tick(48_000, studio_core::Bpm(130.0));
        assert_eq!(audio_length(177_231, scale), Tick(768));
        assert_eq!(audio_length(177_232, scale), Tick(769));
        assert_eq!(audio_length(1, scale), Tick(1));
    }
}
