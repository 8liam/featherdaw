//! The render path must not allocate or free.

#[path = "support/song.rs"]
mod support;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use studio_core::{
    Bpm, ChannelParam, EngineCommand, EngineControl, MixerParam, PlayMode, PreviewRequest,
    ProcessorBox, RenderEffect, RenderSong, Tick,
};
use studio_engine::Renderer;
use studio_engine::config::{DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES};
use studio_plugin::{ParamId, ProcessSetup, ProcessorConfig, ProcessorId, Registry, builtin};
use support::{sample, song};

#[global_allocator]
static ALLOCATOR: AllocDisabler = AllocDisabler;

const SECONDS: usize = 60;
const CHANNELS: u32 = 32;
/// Channels played by the built-in synth, in slots 0 and up.
const INSTRUMENTS: u32 = 4;
/// Inserts with the built-in delay, in slots from `EFFECT_SLOT`.
const DELAYS: u16 = 3;
const EFFECT_SLOT: u32 = 100;

/// A built-in processor, created and prepared outside the no-allocation scope.
#[allow(clippy::expect_used, reason = "test setup")]
fn builtin(id: &str) -> ProcessorBox {
    let registry = Registry::with_builtins();
    let setup = ProcessSetup {
        sample_rate: DEFAULT_SAMPLE_RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let config = ProcessorConfig::new(ProcessorId::new(id));
    ProcessorBox(
        registry
            .instantiate(&config, &setup)
            .expect("built-in")
            .processor,
    )
}

/// The shared song with synth channels and delay inserts.
fn hosted(seed: u64) -> RenderSong {
    let mut song = song(CHANNELS, seed);
    for index in 0..INSTRUMENTS {
        let channel = &mut song.channels[index as usize];
        channel.sample = None;
        channel.instrument = Some(index);
    }
    for track in 1..=DELAYS {
        song.mixer[usize::from(track)].effects[0] = Some(RenderEffect {
            slot: EFFECT_SLOT + u32::from(track),
            mix: 0.5,
        });
    }
    song
}

/// Every processor the song uses.
fn installs() -> Vec<EngineCommand> {
    let synths = (0..INSTRUMENTS).map(|slot| EngineCommand::InstallProcessor {
        slot,
        processor: builtin(builtin::SYNTH_ID),
    });
    let delays = (1..=DELAYS).map(|track| EngineCommand::InstallProcessor {
        slot: EFFECT_SLOT + u32::from(track),
        processor: builtin(builtin::DELAY_ID),
    });
    synths.chain(delays).collect()
}

/// A command of every kind, chosen by callback number.
fn command(step: usize) -> Vec<EngineCommand> {
    let channel = step as u32 % CHANNELS;
    let flag = f32::from(u8::from(step.is_multiple_of(2)));
    match step % 20 {
        0 => vec![EngineCommand::SwapSong(Box::new(hosted(step as u64)))],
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
        15 => vec![EngineCommand::SetProcessorParam {
            slot: step as u32 % INSTRUMENTS,
            param: ParamId(5),
            value: 200.0 + (step % 50) as f64 * 100.0,
        }],
        16 => vec![EngineCommand::SetProcessorParam {
            slot: EFFECT_SLOT + 1,
            param: ParamId(0),
            value: 50.0 + (step % 20) as f64 * 10.0,
        }],
        17 if step % 100 == 17 => vec![EngineCommand::InstallProcessor {
            slot: step as u32 % INSTRUMENTS,
            processor: builtin(builtin::SYNTH_ID),
        }],
        18 if step % 200 == 18 => vec![
            EngineCommand::RemoveProcessor {
                slot: EFFECT_SLOT + 2,
            },
            EngineCommand::InstallProcessor {
                slot: EFFECT_SLOT + 2,
                processor: builtin(builtin::DELAY_ID),
            },
        ],
        _ => Vec::new(),
    }
}

#[test]
fn render_does_not_allocate() {
    let (mut renderer, mut handle) = Renderer::new(DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES);
    // Larger than one sub-block, so the splitting runs too.
    let frames = DEFAULT_BUFFER_FRAMES as usize * 3;
    let mut block = vec![0.0_f32; frames * 2];
    for install in installs() {
        handle.send(install).expect("queue");
    }
    handle
        .send(EngineCommand::SwapSong(Box::new(hosted(0))))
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

/// An effect that allocates in `process` and says so.
#[cfg(feature = "alloc-check")]
struct Allocating;

#[cfg(feature = "alloc-check")]
impl studio_plugin::Processor for Allocating {
    fn prepare(&mut self, _: &ProcessSetup) {}
    fn reset(&mut self) {}
    fn process(&mut self, block: &mut studio_plugin::ProcessBlock<'_>) {
        let scratch = vec![0.5_f32; block.frames];
        for output in block.outputs.iter_mut() {
            output.copy_from_slice(&scratch);
        }
    }
    fn set_param(&mut self, _: ParamId, _: f64) {}
    fn realtime_safe(&self) -> bool {
        false
    }
}

#[cfg(feature = "alloc-check")]
#[test]
fn unsafe_processors_run_inside_an_allocation_permit() {
    let (mut renderer, mut handle) = Renderer::new(DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES);
    let mut block = vec![0.0_f32; DEFAULT_BUFFER_FRAMES as usize * 2];
    let mut song = song(1, 0);
    song.mixer[0].effects[0] = Some(RenderEffect {
        slot: EFFECT_SLOT,
        mix: 1.0,
    });
    for command in [
        EngineCommand::InstallProcessor {
            slot: EFFECT_SLOT,
            processor: ProcessorBox(Box::new(Allocating)),
        },
        EngineCommand::SwapSong(Box::new(song)),
    ] {
        handle.send(command).expect("queue");
    }
    for _ in 0..8 {
        assert_no_alloc(|| renderer.render(&mut block));
    }
    // The effect replaced the master's input, so its output reached the device.
    assert!(block.iter().any(|sample| *sample != 0.0));
}
