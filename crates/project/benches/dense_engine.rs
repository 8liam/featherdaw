//! Engine cost on a dense, synthetic project built only from builtins.
//!
//! Run with `cargo bench -p studio-project --bench dense_engine`. Builds 32
//! channels across the builtin instruments and the native sampler, 16 mixer
//! tracks with three or four builtin effects each, two send returns and
//! automation on every strip. Renders 60 s at 48 kHz in 256-frame callbacks,
//! five times, and prints the best run as ns per frame and real-time factor,
//! the same for the sum of each callback's fastest time across runs, which
//! holds steady on a busy machine, plus a hash of the output so a change that alters the audio shows up.

#![allow(clippy::expect_used, clippy::panic, reason = "bench")]

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use studio_core::{
    Automation, AutomationPoint, AutomationTarget, Bpm, Channel, ChannelKind, Clip, ClipSource,
    CurveShape, EffectSlot, EngineCommand, EngineControl, MixerAutomation, MixerSend,
    MixerTrackIndex, Note, Pattern, PatternLane, PatternLength, PlayMode, ProcessorKey, Project,
    SampleBuffer, SamplePool, SampleRef, Tick,
};
use studio_engine::Renderer;
use studio_engine::config::MAX_BLOCK_FRAMES;
use studio_plugin::{
    ProcessSetup, ProcessorConfig, ProcessorId, ProcessorState, Registry, builtin,
};
use studio_project::compile_offline;

const RATE: u32 = 48_000;
const BLOCK_FRAMES: usize = 256;
const SECONDS: usize = 60;
const RUNS: usize = 5;
const OUTPUT_CHANNELS: usize = 2;
const TEMPO: f64 = 120.0;
const BAR: u64 = 384;
const STEP: u64 = 24;
const STEPS_PER_BAR: u64 = 16;
const PATTERN_BARS: u64 = 4;
const SONG_BARS: u64 = 32;
const CHANNELS: usize = 32;
const INSERTS: u16 = 16;
const REVERB_RETURN: MixerTrackIndex = MixerTrackIndex(17);
const DELAY_RETURN: MixerTrackIndex = MixerTrackIndex(18);
const SEND_LEVEL: f32 = 0.25;
const SAMPLE_SECONDS: usize = 2;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const NANOS_PER_SECOND: f64 = 1e9;

/// Instruments dealt round the channels. `None` is the native sampler.
const INSTRUMENTS: [Option<&str>; 8] = [
    Some(builtin::SYNTH_ID),
    Some(builtin::WAVETABLE_ID),
    Some(builtin::DRUMS_ID),
    None,
    Some(builtin::DRAWBAR_ID),
    Some(builtin::TINES_ID),
    Some(builtin::FM_ID),
    Some(builtin::TRIOSC_ID),
];

/// Effect chains dealt round the inserts.
const CHAINS: [&[&str]; 4] = [
    &[builtin::EQ_ID, builtin::COMPRESSOR_ID, builtin::REVERB_ID],
    &[
        builtin::EQ_ID,
        builtin::COMPRESSOR_ID,
        builtin::DELAY_ID,
        builtin::PLATE_ID,
    ],
    &[builtin::FILTER_ID, builtin::CHORUS_ID, builtin::DELAY_ID],
    &[
        builtin::EQ_ID,
        builtin::DISTORTION_ID,
        builtin::COMPRESSOR_ID,
        builtin::PLATE_ID,
    ],
];

fn first_param(registry: &Registry, id: &str) -> studio_plugin::ParamId {
    let factory = registry
        .get(&ProcessorId::new(id))
        .unwrap_or_else(|| panic!("{id} is not registered"));
    let instance = factory
        .create(&ProcessorState::default())
        .unwrap_or_else(|error| panic!("{id}: {error}"));
    instance.controller.params()[0].id
}

fn note(project: &mut Project, step: u64, key: u8, steps: u64, velocity: f32) -> Note {
    Note {
        id: project.allocate_note_id(),
        start: Tick(step * STEP),
        length: Tick(steps * STEP),
        key,
        velocity,
        pan: 0.0,
        muted: false,
        expr: Default::default(),
    }
}

/// Points every bar, swinging between `low` and `high`.
fn wobble(
    project: &mut Project,
    name: &str,
    target: AutomationTarget,
    low: f32,
    high: f32,
) -> Clip {
    let id = project.allocate_automation_id();
    let mut automation = Automation::flat(id, name, target, low, Tick(0));
    automation.points = (0..=SONG_BARS)
        .map(|bar| AutomationPoint {
            time: Tick(bar * BAR),
            value: if bar % 2 == 0 { low } else { high },
            shape: CurveShape::Single,
            tension: 0.0,
        })
        .collect();
    project.automation.push(automation);
    Clip {
        id: project.allocate_clip_id(),
        track: project.playlist.tracks[1].id,
        start: Tick::ZERO,
        length: Tick(SONG_BARS * BAR),
        source: ClipSource::Automation {
            automation: id,
            offset: Tick::ZERO,
        },
        muted: false,
    }
}

fn build(registry: &Registry, pool: &mut SamplePool) -> Project {
    let mut project = Project::new_default();
    project.tempo = Bpm(TEMPO);
    project.channels.clear();
    project.patterns.clear();

    let sample = project.allocate_sample_id();
    project.samples.push(SampleRef {
        id: sample,
        path: PathBuf::from("bench.wav"),
        relative_path: None,
    });
    let frames = RATE as usize * SAMPLE_SECONDS;
    pool.insert(
        sample,
        Arc::new(SampleBuffer {
            sample_rate: RATE,
            channels: 2,
            frames,
            data: (0..frames * 2)
                .map(|index| {
                    let decay = 1.0 - (index % frames) as f32 / frames as f32;
                    ((index % 97) as f32 / 97.0 - 0.5) * 0.3 * decay
                })
                .collect(),
        }),
    );

    let mut automated = Vec::new();
    for insert in 1..=INSERTS {
        let chain = CHAINS[usize::from(insert) % CHAINS.len()];
        let track = &mut project.mixer.tracks[usize::from(insert)];
        track.sends = vec![
            MixerSend {
                to: REVERB_RETURN,
                level: SEND_LEVEL,
                sidechain: false,
            },
            MixerSend {
                to: DELAY_RETURN,
                level: SEND_LEVEL,
                sidechain: false,
            },
        ];
        for (index, id) in chain.iter().enumerate() {
            let slot = project.allocate_effect_slot_id();
            project.mixer.tracks[usize::from(insert)]
                .effects
                .push(EffectSlot::new(
                    slot,
                    ProcessorConfig::new(ProcessorId::new(*id)),
                ));
            if index == 0 {
                automated.push((slot, first_param(registry, id)));
            }
        }
    }
    for (track, id) in [
        (REVERB_RETURN, builtin::REVERB_ID),
        (DELAY_RETURN, builtin::DELAY_ID),
    ] {
        let slot = project.allocate_effect_slot_id();
        project.mixer.tracks[usize::from(track.0)]
            .effects
            .push(EffectSlot::new(
                slot,
                ProcessorConfig::new(ProcessorId::new(id)),
            ));
    }
    let slot = project.allocate_effect_slot_id();
    project.mixer.tracks[0].effects.push(EffectSlot::new(
        slot,
        ProcessorConfig::new(ProcessorId::new(builtin::LIMITER_ID)),
    ));

    let pattern_id = project.allocate_pattern_id();
    let mut pattern = Pattern::numbered(pattern_id, 1);
    pattern.length = PatternLength::Steps((PATTERN_BARS * STEPS_PER_BAR) as u32);
    for index in 0..CHANNELS {
        let id = project.allocate_channel_id();
        let instrument = INSTRUMENTS[index % INSTRUMENTS.len()];
        let mut channel = match instrument {
            Some(processor) => Channel::instrument(
                id,
                format!("Ch {index}"),
                ProcessorConfig::new(ProcessorId::new(processor)),
            ),
            None => {
                let mut channel = Channel::sampler(id, format!("Ch {index}"));
                channel.kind = ChannelKind::Sampler {
                    sample: Some(sample),
                    root_key: 60,
                };
                channel
            }
        };
        channel.mixer_track = MixerTrackIndex(index as u16 % INSERTS + 1);
        channel.volume = 0.5;
        project.channels.push(channel);

        let steps = PATTERN_BARS * STEPS_PER_BAR;
        let base = 48 + (index % 12) as u8;
        let notes = if instrument == Some(builtin::DRUMS_ID) || instrument.is_none() {
            (0..steps)
                .filter(|step| step % 2 == 0)
                .map(|step| note(&mut project, step, 36 + (step % 4) as u8, 1, 0.8))
                .collect()
        } else {
            (0..steps)
                .step_by(4)
                .flat_map(|step| [0, 4, 7].map(|offset| (step, base + offset)))
                .map(|(step, key)| note(&mut project, step, key, 3, 0.7))
                .collect()
        };
        pattern.lanes.push(PatternLane { channel: id, notes });
    }
    project.patterns.push(pattern);

    let track = project.playlist.tracks[0].id;
    for bar in (0..SONG_BARS).step_by(PATTERN_BARS as usize) {
        let clip = Clip {
            id: project.allocate_clip_id(),
            track,
            start: Tick(bar * BAR),
            length: Tick(PATTERN_BARS * BAR),
            source: ClipSource::Pattern {
                pattern: pattern_id,
                offset: Tick::ZERO,
            },
            muted: false,
        };
        project.playlist.clips.push(clip);
    }
    for insert in 1..=INSERTS {
        let target = AutomationTarget::MixerTrack {
            track: MixerTrackIndex(insert),
            param: MixerAutomation::Volume,
        };
        let clip = wobble(&mut project, "Volume", target, 0.6, 0.8);
        project.playlist.clips.push(clip);
    }
    for (slot, param) in automated {
        let target = AutomationTarget::Processor {
            owner: ProcessorKey::Effect(slot),
            param,
        };
        let clip = wobble(&mut project, "Effect", target, 0.3, 0.7);
        project.playlist.clips.push(clip);
    }
    project
}

fn main() {
    let registry = Arc::new(Registry::with_builtins());
    let mut pool = SamplePool::new();
    let project = build(&registry, &mut pool);
    let setup = ProcessSetup {
        sample_rate: RATE,
        max_block_frames: MAX_BLOCK_FRAMES,
    };
    let callbacks = RATE as usize * SECONDS / BLOCK_FRAMES;
    let mut block = vec![0.0_f32; BLOCK_FRAMES * OUTPUT_CHANNELS];
    let mut best = Duration::MAX;
    // Every run does the same work per callback, so the fastest time of
    // each callback across runs filters out preemption on a busy machine.
    let mut fastest = vec![Duration::MAX; callbacks];
    let mut hash = None;
    for _ in 0..RUNS {
        let (song, commands) = compile_offline(&project, &pool, Arc::clone(&registry), setup);
        let (mut renderer, mut handle) = Renderer::new(RATE, MAX_BLOCK_FRAMES);
        let start = [
            EngineCommand::SwapSong(Box::new(song)),
            EngineCommand::SetPlayMode(PlayMode::Song),
            EngineCommand::Play,
        ];
        for command in commands.into_iter().chain(start) {
            handle.send(command).expect("queue");
        }
        let mut spent = Duration::ZERO;
        let mut run_hash = FNV_OFFSET;
        for fastest in &mut fastest {
            let begin = Instant::now();
            renderer.render(&mut block);
            let elapsed = begin.elapsed();
            spent += elapsed;
            *fastest = (*fastest).min(elapsed);
            handle.collect_garbage();
            for sample in &block {
                for byte in sample.to_bits().to_le_bytes() {
                    run_hash = (run_hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME);
                }
            }
        }
        match hash {
            None => hash = Some(run_hash),
            Some(first) => assert_eq!(first, run_hash, "renders differ between runs"),
        }
        best = best.min(spent);
    }
    let frames = (callbacks * BLOCK_FRAMES) as f64;
    let report = |label: &str, spent: Duration| {
        let ns_per_frame = spent.as_secs_f64() * NANOS_PER_SECOND / frames;
        let realtime = SECONDS as f64 / spent.as_secs_f64();
        println!(
            "dense_engine {label}: {spent:?} for {SECONDS} s, {ns_per_frame:.1} ns/frame, \
             {realtime:.1}x real time"
        );
    };
    report(&format!("best of {RUNS}"), best);
    report("fastest callbacks", fastest.iter().sum());
    println!(
        "dense_engine output hash {:016x}",
        hash.unwrap_or(FNV_OFFSET)
    );
}
