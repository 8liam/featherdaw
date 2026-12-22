//! The browser preview voice.

use std::sync::Arc;

use studio_core::{Garbage, PreviewRequest, SampleBuffer};

use crate::config::{MASTER_TRACK, PREVIEW_SLOTS};
use crate::mixer::mixer::Mixer;
use crate::renderer::renderer::trash::Trash;
use crate::voice::pool::declick_frames;
use crate::voice::sampler::{Voice, VoiceOrigin, VoiceStart};

/// One preview, plus the one it replaced while that fades out.
pub(crate) struct Preview {
    current: Option<Voice>,
    fading: [Option<Voice>; PREVIEW_SLOTS - 1],
    declick: u32,
    sample_rate: u32,
}

impl Preview {
    pub(crate) fn new(sample_rate: u32) -> Self {
        Self {
            current: None,
            fading: std::array::from_fn(|_| None),
            declick: declick_frames(sample_rate),
            sample_rate,
        }
    }

    /// Replaces the preview. Needs `trash.has_room()`.
    pub(crate) fn start(&mut self, request: PreviewRequest, trash: &mut Trash) {
        let step = f64::from(request.buffer.sample_rate) / f64::from(self.sample_rate);
        let mut voice = Voice::new(
            VoiceStart {
                buffer: request.buffer,
                origin: VoiceOrigin::Preview,
                owner: None,
                channel: 0,
                key: 0,
                position: 0.0,
                step,
                velocity: 1.0,
                note_pan: 0.0,
                release_in: request.max_frames.map(|frames| frames as u64),
                glide: None,
                envelope: None,
            },
            self.declick,
        );
        voice.snap_gains((1.0, 1.0));
        if let Some(mut old) = self.current.replace(voice) {
            old.release();
            // The oldest fading voice makes way.
            self.fading.rotate_right(1);
            if let Some(evicted) = self.fading[0].replace(old) {
                discard(evicted.buffer, trash);
            }
        }
    }

    pub(crate) fn stop(&mut self) {
        if let Some(voice) = &mut self.current {
            voice.release();
        }
    }

    pub(crate) fn render(&mut self, mixer: &mut Mixer, offset: usize, frames: usize) {
        for voice in self
            .current
            .iter_mut()
            .chain(self.fading.iter_mut().flatten())
        {
            voice.render(mixer.bus(MASTER_TRACK, offset, frames));
        }
    }

    pub(crate) fn reap(&mut self, trash: &mut Trash) {
        for slot in std::iter::once(&mut self.current).chain(self.fading.iter_mut()) {
            if slot.as_ref().is_some_and(Voice::finished)
                && trash.has_room()
                && let Some(voice) = slot.take()
            {
                discard(voice.buffer, trash);
            }
        }
    }
}

fn discard(buffer: Arc<SampleBuffer>, trash: &mut Trash) {
    trash.discard(Garbage::Sample(buffer));
}
