//! The render path must not allocate or free.

#[path = "support/song.rs"]
mod support;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use studio_core::{
    Bpm, ChannelParam, EngineCommand, EngineControl, MixerParam, PlayMode, PreviewRequest, Tick,
};
use studio_engine::Renderer;
use studio_engine::config::{DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES};
use support::{sample, song};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const SECONDS: usize = 60;
const CHANNELS: u32 = 32;

/// A command of every kind, chosen by callback number.
fn command(step: usize) -> Vec<EngineCommand> {
    let channel = step as u32 % CHANNELS;
    let flag = f32::from(u8::from(step.is_multiple_of(2)));
    match step % 20 {
        0 => vec![EngineCommand::SwapSong(Box::new(song(
            CHANNELS,
            step as u64,
        )))],
        1 => vec![EngineCommand::Preview(PreviewRequest {
            buffer: sample(2_000),
            max_frames: (step.is_multiple_of(3)).then_some(500),
        })],
        2 => vec![EngineCommand::NoteOn {
            channel,
            key: 64,
            velocity: 0.8,
        }],
        3 => vec![EngineCommand::NoteOff {
            channel: (step - 1) as u32 % CHANNELS,
            key: 64,
        }],
        4 => vec![EngineCommand::SetTempo(Bpm(90.0 + (step % 90) as f64))],
        5 => vec![EngineCommand::SetChannelParam {
            channel,
            param: ChannelParam::Volume,
            value: 0.7,
        }],
        6 => vec![EngineCommand::SetMixerParam {
            track: (step % 17) as u16,
            param: MixerParam::Solo,
            value: flag,
        }],
        7 => vec![EngineCommand::SetMetronome(step % 2 == 1)],
        8 if step % 200 == 8 => vec![EngineCommand::Panic],
        9 if step % 100 == 9 => vec![EngineCommand::Pause, EngineCommand::Play],
        10 if step % 300 == 10 => vec![EngineCommand::Stop, EngineCommand::Play],
        11 if step % 100 == 11 => vec![EngineCommand::SetPosition(Tick(step as u64 % 1_500))],
        12 => vec![EngineCommand::StopPreview],
        13 if step % 400 == 13 => {
            let mode = if step % 800 == 13 {
                PlayMode::Pattern
            } else {
                PlayMode::Song
            };
            vec![EngineCommand::SetPlayMode(mode), EngineCommand::Play]
        }
        14 if step % 60 == 14 => vec![EngineCommand::SetCurrentPattern(step as u32 % 2)],
        _ => Vec::new(),
    }
}

#[test]
fn render_does_not_allocate() {
    let (mut renderer, mut handle) = Renderer::new(DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES);
    // Larger than one sub-block, so the splitting runs too.
    let frames = DEFAULT_BUFFER_FRAMES as usize * 3;
    let mut block = vec![0.0_f32; frames * 2];
    handle
        .send(EngineCommand::SwapSong(Box::new(song(CHANNELS, 0))))
        .expect("queue");
    handle
        .send(EngineCommand::SetPlayMode(PlayMode::Song))
        .expect("queue");
    handle.send(EngineCommand::Play).expect("queue");

    let mut heard = 0_usize;
    for step in 0..SECONDS * DEFAULT_SAMPLE_RATE as usize / frames {
        for next in command(step) {
            handle.send(next).expect("queue");
        }
        assert_no_alloc(|| renderer.render(&mut block));
        heard += usize::from(block.iter().any(|sample| *sample != 0.0));
        // Drain rarely, so the ring fills up and the holding slots are used.
        if step.is_multiple_of(64) {
            handle.collect_garbage();
        }
    }
    assert!(heard > 1_000, "the song was mostly silent: {heard}");
}
