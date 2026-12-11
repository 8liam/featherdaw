//! Audio clips from imported files and recorded takes.

use std::path::Path;

use studio_core::time::frames_per_tick;
use studio_core::{
    Channel, ChannelKind, Clip, ClipSource, Edit, PlaylistTrackId, SampleId, SampleRef, Tick,
};

use super::ProjectStore;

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
