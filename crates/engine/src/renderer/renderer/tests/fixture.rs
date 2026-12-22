//! A one-channel song and a renderer to drive it.

use std::sync::Arc;

use studio_core::{
    Bpm, EngineCommand, EngineControl, EngineState, RenderChannel, RenderClip, RenderClipKind,
    RenderMixerTrack, RenderNote, RenderPattern, RenderSong, SampleBuffer, Tick,
};

use crate::config::MAX_BLOCK_FRAMES;
use crate::handle::EngineHandle;
use crate::renderer::Renderer;

pub(super) const RATE: u32 = 48_000;
/// Frames per tick at 48 kHz and 120 BPM.
pub(super) const TICK: usize = 250;
pub(super) const BAR: u64 = 384;
pub(super) const LEVEL: f32 = 0.5;

/// A constant signal, so every output value is easy to predict.
pub(super) fn dc(frames: usize) -> Arc<SampleBuffer> {
    Arc::new(SampleBuffer {
        sample_rate: RATE,
        channels: 1,
        frames,
        data: vec![LEVEL; frames].into_boxed_slice(),
    })
}

pub(super) fn channel(mixer_track: u16) -> RenderChannel {
    RenderChannel {
        sample: Some(dc(RATE as usize * 4)),
        root_key: 60,
        volume: 1.0,
        pan: 0.0,
        muted: false,
        pitch: 0.0,
        mixer_track,
        instrument: None,
        voice: Default::default(),
        children: Vec::new(),
    }
}

pub(super) fn note(start: u64, length: u64, channel: u32) -> RenderNote {
    RenderNote {
        start: Tick(start),
        length: Tick(length),
        channel,
        key: 60,
        velocity: 1.0,
        release: studio_core::DEFAULT_NOTE_RELEASE,
        pan: 0.0,
        glide: Default::default(),
        fine_pitch: 0.0,
        curve: None,
    }
}

pub(super) fn track(route_to: u16) -> RenderMixerTrack {
    RenderMixerTrack {
        volume: 1.0,
        pan: 0.0,
        muted: false,
        solo: false,
        route_to,
        effects: Default::default(),
        sends: [None; studio_core::MAX_MIXER_SENDS],
        stereo: studio_core::RenderStereo::NEUTRAL,
    }
}

/// 120 BPM, one channel on insert 1, one bar with the given notes, and one clip
/// of that pattern as the song.
pub(super) fn song(notes: Vec<RenderNote>) -> RenderSong {
    RenderSong {
        tempo: Bpm(120.0),
        time_signature: studio_core::TimeSignature::default(),
        channels: vec![channel(1)],
        patterns: vec![RenderPattern {
            length: Tick(BAR),
            notes,
        }],
        clips: vec![RenderClip {
            start: Tick::ZERO,
            end: Tick(BAR),
            kind: RenderClipKind::Pattern {
                pattern: 0,
                offset: Tick::ZERO,
            },
        }],
        mixer: vec![track(0), track(0), track(0)],
        song_length: Tick(BAR),
        loop_region: None,
        markers: Vec::new(),
        automation: Vec::new(),
        tempo_map: Default::default(),
        clip_buffers: Vec::new(),
        controllers: Vec::new(),
        performance: Default::default(),
        curves: Vec::new(),
    }
}

pub(super) struct Rig {
    pub(super) renderer: Renderer,
    pub(super) handle: EngineHandle,
}

impl Rig {
    pub(super) fn new(song: RenderSong) -> Rig {
        let (renderer, handle) = Renderer::new(RATE, MAX_BLOCK_FRAMES);
        let mut rig = Rig { renderer, handle };
        rig.send(EngineCommand::SwapSong(Box::new(song)));
        rig
    }

    pub(super) fn playing(song: RenderSong) -> Rig {
        let mut rig = Rig::new(song);
        rig.send(EngineCommand::Play);
        rig
    }

    pub(super) fn send(&mut self, command: EngineCommand) {
        self.handle.send(command).unwrap();
    }

    /// Renders `frames` and returns the left channel.
    pub(super) fn left(&mut self, frames: usize) -> Vec<f32> {
        self.stereo(frames).iter().step_by(2).copied().collect()
    }

    pub(super) fn stereo(&mut self, frames: usize) -> Vec<f32> {
        let mut out = vec![0.0; frames * 2];
        for block in out.chunks_mut(MAX_BLOCK_FRAMES * 2) {
            self.renderer.render(block);
        }
        out
    }

    pub(super) fn state(&mut self) -> EngineState {
        self.handle.latest_state().clone()
    }
}

pub(super) fn first_sound(samples: &[f32]) -> Option<usize> {
    samples.iter().position(|sample| sample.abs() > 1e-6)
}
