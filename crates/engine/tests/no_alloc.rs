//! The render path must not allocate or free.

#[path = "support/song.rs"]
mod support;

use assert_no_alloc::{AllocDisabler, assert_no_alloc};
use std::sync::Arc;

use studio_core::audio::{LaunchTarget, RenderLaunchContent, RenderLaunchSlot};
use studio_core::{
    ArpChord, ArpDirection, ArpSettings, AutomationPoint, AutomationScale, Bpm, ChannelId,
    ChannelParam, CurveKey, CurvePoint, CurveShape, EngineCommand, EngineControl, ExpressionKind,
    MixerParam, NoteCurves, NoteId, PatternId, PlayMode, PreviewRequest, ProcessorBox,
    RenderAutomation, RenderAutomationSpan, RenderAutomationTarget, RenderController,
    RenderControllerKind, RenderControllerTarget, RenderCurve, RenderEffect, RenderSend,
    RenderSong, Tick,
};
use studio_core::{LaunchMode, LaunchQuantize, MAX_LAUNCH_LANES, PlaylistTrackId};
use studio_core::{MAX_MONITOR_ROUTES, MonitorInput, MonitorRoute, PrintCapture};
use studio_engine::Renderer;
use studio_engine::config::{DEFAULT_BUFFER_FRAMES, DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES};
use studio_engine::monitor::{monitor_ring, print_ring};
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
/// Slot of a limiter on the send bus. Its lookahead latency turns on delay
/// compensation for every path that does not pass through it.
const LIMITER_SLOT: u32 = EFFECT_SLOT + DELAYS as u32 + 1;
/// A compressor keyed by a sidechain send.
const COMPRESSOR_SLOT: u32 = LIMITER_SLOT + 1;
/// Insert that holds the keyed compressor.
const KEYED_TRACK: usize = 7;
/// A pitch corrector on the first monitored insert, which is printed.
const CORRECTOR_SLOT: u32 = COMPRESSOR_SLOT + 1;
/// The monitored insert the corrector sits on.
const VOCAL_TRACK: u16 = 1;
/// The corrector's low latency switch.
const LOW_LATENCY_PARAM: ParamId = ParamId(7);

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

/// One lane per kind of target, each a rising then falling envelope.
fn automation() -> Vec<RenderAutomation> {
    let points: Arc<[AutomationPoint]> = Arc::from(vec![
        AutomationPoint {
            time: Tick(0),
            value: 0.2,
            shape: CurveShape::Single,
            tension: 0.4,
        },
        AutomationPoint {
            time: Tick(384),
            value: 0.9,
            shape: CurveShape::Smooth,
            tension: 0.0,
        },
        AutomationPoint {
            time: Tick(768),
            value: 0.1,
            shape: CurveShape::Stairs,
            tension: 0.0,
        },
        AutomationPoint {
            time: Tick(1_152),
            value: 0.6,
            shape: CurveShape::Hold,
            tension: 0.0,
        },
    ]);
    let linear = |min: f64, max: f64| AutomationScale::Linear { min, max };
    let targets = [
        (RenderAutomationTarget::ChannelVolume(5), linear(0.0, 1.25)),
        (RenderAutomationTarget::ChannelPan(6), linear(-1.0, 1.0)),
        (RenderAutomationTarget::ChannelPitch(7), linear(-12.0, 12.0)),
        (RenderAutomationTarget::MixerVolume(2), linear(0.0, 2.0)),
        (RenderAutomationTarget::MixerPan(3), linear(-1.0, 1.0)),
        (
            RenderAutomationTarget::MixerSend { track: 1, to: 5 },
            linear(0.0, 2.0),
        ),
        (
            RenderAutomationTarget::EffectMix { track: 1, index: 0 },
            linear(0.0, 1.0),
        ),
        (
            RenderAutomationTarget::EffectEnabled { track: 2, index: 0 },
            linear(0.0, 1.0),
        ),
        (
            RenderAutomationTarget::Processor {
                slot: 0,
                param: ParamId(5),
            },
            linear(20.0, 20_000.0),
        ),
        (RenderAutomationTarget::Tempo, linear(60.0, 180.0)),
    ];
    targets
        .into_iter()
        .map(|(target, scale)| RenderAutomation {
            target,
            scale,
            spans: vec![
                RenderAutomationSpan {
                    start: Tick(0),
                    end: Tick(1_000),
                    offset: Tick(0),
                    points: Arc::clone(&points),
                },
                RenderAutomationSpan {
                    start: Tick(1_200),
                    end: Tick(1_500),
                    offset: Tick(200),
                    points: Arc::clone(&points),
                },
            ],
        })
        .collect()
}

/// The shared song with synth channels, delay inserts and automation.
fn hosted(seed: u64) -> RenderSong {
    let mut song = song(CHANNELS, seed);
    for index in 0..INSTRUMENTS {
        let channel = &mut song.channels[index as usize];
        channel.sample = None;
        channel.instrument = Some(index);
    }
    // Every note of the synths bends as it sounds.
    let line = |to: f32| {
        let point = |at, value| CurvePoint {
            at: Tick(at),
            value,
        };
        vec![point(0, 0.0), point(48, to)]
    };
    song.curves = vec![RenderCurve {
        key: CurveKey {
            pattern: PatternId(1),
            channel: ChannelId(1),
            note: NoteId(1),
        },
        curves: Arc::new(NoteCurves {
            bend: line(12.0),
            pressure: line(1.0),
            timbre: line(1.0),
        }),
    }];
    for note in song.patterns.iter_mut().flat_map(|p| &mut p.notes) {
        note.curve = (note.channel < INSTRUMENTS).then_some(0);
    }
    // Voice rules: cut groups across samplers and an instrument, mono with
    // portamento, and arpeggios on a sampler and an instrument.
    for index in [0, 4, 5, 6] {
        song.channels[index].voice.cut = 1;
        song.channels[index].voice.cut_by = 1;
    }
    song.channels[1].voice.mono = true;
    song.channels[8].voice.mono = true;
    song.channels[8].voice.porta = true;
    for (index, direction) in [(2, ArpDirection::Random), (9, ArpDirection::Sticky)] {
        song.channels[index].voice.arp = ArpSettings {
            direction,
            range: 2,
            time_ticks: 6,
            chord: ArpChord::Major7,
            ..ArpSettings::default()
        };
    }
    for track in 1..=DELAYS {
        song.mixer[usize::from(track)].effects[0] =
            Some(RenderEffect::on(EFFECT_SLOT + u32::from(track), 0.5));
    }
    song.mixer[usize::from(VOCAL_TRACK)].effects[1] = Some(RenderEffect::on(CORRECTOR_SLOT, 1.0));
    // Sends, including a send into a track that routes elsewhere.
    song.mixer[1].sends[0] = Some(RenderSend {
        to: 5,
        level: 0.5,
        sidechain: false,
    });
    song.mixer[2].sends[0] = Some(RenderSend {
        to: 5,
        level: 0.3,
        sidechain: false,
    });
    song.mixer[2].sends[1] = Some(RenderSend {
        to: 6,
        level: 0.3,
        sidechain: false,
    });
    song.mixer[5].route_to = 6;
    song.mixer[5].effects[0] = Some(RenderEffect::on(LIMITER_SLOT, 1.0));
    // A sidechain send into a keyed compressor, and a peak controller that
    // follows insert 1 and drives a mixer volume and a processor parameter.
    song.mixer[3].sends[0] = Some(RenderSend {
        to: KEYED_TRACK as u16,
        level: 1.0,
        sidechain: true,
    });
    song.mixer[KEYED_TRACK].effects[0] = Some(RenderEffect::on(COMPRESSOR_SLOT, 1.0));
    // The compressor's threshold, in dB.
    let threshold = AutomationScale::Linear {
        min: -60.0,
        max: 0.0,
    };
    let link = |output: u8, target: RenderAutomationTarget, scale: AutomationScale| {
        RenderControllerTarget {
            output,
            target,
            scale,
            min: 0.1,
            max: 0.9,
            curve: 0.2,
        }
    };
    let unit = AutomationScale::Linear { min: 0.0, max: 1.0 };
    let wobble = studio_core::Lfo {
        shape: studio_core::LfoShape::Triangle,
        speed_hz: 3.0,
        sync_beats: Some(0.5),
        amount: 0.3,
    };
    song.controllers.push(RenderController {
        kind: RenderControllerKind::Peak {
            source: 1,
            base: 0.2,
            volume: 0.8,
            tension: 0.3,
            attack_ms: 2.0,
            release_ms: 100.0,
        },
        lfo: wobble,
        targets: vec![
            link(0, RenderAutomationTarget::MixerVolume(4), unit.clone()),
            link(
                0,
                RenderAutomationTarget::Processor {
                    slot: COMPRESSOR_SLOT,
                    param: ParamId(0),
                },
                threshold,
            ),
        ],
    });
    let envelope_points: Arc<[AutomationPoint]> = Arc::from(vec![
        AutomationPoint {
            time: Tick(0),
            value: 0.0,
            shape: CurveShape::Single,
            tension: 0.0,
        },
        AutomationPoint {
            time: Tick(48),
            value: 1.0,
            shape: CurveShape::Smooth,
            tension: 0.0,
        },
        AutomationPoint {
            time: Tick(192),
            value: 0.2,
            shape: CurveShape::Single,
            tension: 0.0,
        },
    ]);
    song.controllers.push(RenderController {
        kind: RenderControllerKind::Envelope {
            channel: Some(0),
            points: envelope_points,
            sustain: Some(1),
        },
        lfo: studio_core::Lfo {
            sync_beats: None,
            ..wobble
        },
        targets: vec![link(0, RenderAutomationTarget::MixerPan(5), unit.clone())],
    });
    song.controllers.push(RenderController {
        kind: RenderControllerKind::Keyboard {
            channel: Some(1),
            key_low: 36,
            key_high: 96,
        },
        lfo: studio_core::Lfo::default(),
        targets: vec![
            link(0, RenderAutomationTarget::MixerPan(6), unit.clone()),
            link(1, RenderAutomationTarget::MixerVolume(6), unit.clone()),
        ],
    });
    #[allow(clippy::expect_used, reason = "test setup")]
    let formula =
        studio_core::parse_formula("clamp(a + 0.5 * sin(beat * pi) * b + frac(time), 0, 1)")
            .expect("formula");
    song.controllers.push(RenderController {
        kind: RenderControllerKind::Formula {
            ops: formula.ops().to_vec(),
            inputs: [0.2, 0.5, 0.0],
        },
        lfo: studio_core::Lfo::default(),
        targets: vec![link(0, RenderAutomationTarget::MixerPan(8), unit.clone())],
    });
    song.controllers.push(RenderController {
        kind: RenderControllerKind::Xy { x: 0.3, y: 0.7 },
        lfo: studio_core::Lfo::default(),
        targets: vec![
            link(0, RenderAutomationTarget::MixerPan(9), unit.clone()),
            link(1, RenderAutomationTarget::MixerVolume(9), unit),
        ],
    });
    song.automation = automation();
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
    let limiter = EngineCommand::InstallProcessor {
        slot: LIMITER_SLOT,
        processor: builtin(builtin::LIMITER_ID),
    };
    let compressor = EngineCommand::InstallProcessor {
        slot: COMPRESSOR_SLOT,
        processor: builtin(builtin::COMPRESSOR_ID),
    };
    let corrector = EngineCommand::InstallProcessor {
        slot: CORRECTOR_SLOT,
        processor: builtin(builtin::PITCH_CORRECTOR_ID),
    };
    synths
        .chain(delays)
        .chain([limiter, compressor, corrector])
        .collect()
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
        2 => vec![
            EngineCommand::NoteOn {
                channel,
                key: 64,
                velocity: 0.8,
            },
            EngineCommand::NoteExpression {
                channel,
                key: 64,
                kind: ExpressionKind::ALL[step % ExpressionKind::ALL.len()],
                value: 0.7,
            },
        ],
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
        14 => vec![EngineCommand::SetMixerSendLevel {
            track: 2,
            to: 5,
            level: (step % 10) as f32 / 10.0,
        }],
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
        19 => vec![EngineCommand::PitchBend {
            channel: step as u32 % CHANNELS,
            value: (step % 21) as f32 / 10.0 - 1.0,
        }],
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
    // Live input monitored through two tracks, fed between callbacks.
    let (mut feeder, ring) = monitor_ring(2, frames * 8);
    handle
        .send(EngineCommand::SetMonitorInput(Some(MonitorInput(
            Box::new(ring),
        ))))
        .expect("queue");
    let mut routes = [None; MAX_MONITOR_ROUTES];
    routes[0] = Some(MonitorRoute { track: 1, pair: 0 });
    routes[1] = Some(MonitorRoute { track: 3, pair: 0 });
    handle
        .send(EngineCommand::SetMonitorRoutes(routes))
        .expect("queue");
    // The corrected vocal is printed while recording, read off the thread.
    let (sink, mut printed) = print_ring(frames * 64);
    handle
        .send(EngineCommand::SetPrintCapture(Some(PrintCapture {
            track: VOCAL_TRACK,
            sink: Box::new(sink),
        })))
        .expect("queue");
    handle
        .send(EngineCommand::StartRecording {
            count_in_bars: 0,
            loop_song: false,
        })
        .expect("queue");
    let mut drained = Vec::with_capacity(frames * 64);
    let mut total_printed = 0_usize;
    let input: Vec<f32> = (0..frames * 2)
        .map(|index| 0.2 * (index as f32 * 0.03).sin())
        .collect();

    let mut heard = 0_usize;
    for step in 0..SECONDS * DEFAULT_SAMPLE_RATE as usize / frames {
        for next in command(step) {
            handle.send(next).expect("queue");
        }
        feeder.push(&input);
        if step % 50 == 25 {
            handle
                .send(EngineCommand::SetProcessorParam {
                    slot: CORRECTOR_SLOT,
                    param: LOW_LATENCY_PARAM,
                    value: f64::from(u8::from(step % 100 == 25)),
                })
                .expect("queue");
        }
        assert_no_alloc(|| renderer.render(&mut block));
        drained.clear();
        total_printed += printed.drain_into(&mut drained);
        heard += usize::from(block.iter().any(|sample| *sample != 0.0));
        // Drain rarely, so the ring fills up and the holding slots are used.
        if step.is_multiple_of(64) {
            handle.collect_garbage();
        }
    }
    assert!(heard > 1_000, "the song was mostly silent: {heard}");
    assert!(total_printed > 0, "nothing was printed");
}

/// The hosted song with a launch grid wider than the engine's lanes: patterns
/// and audio on odd loop lengths, every mode, and a stop slot per track.
fn launchable(seed: u64) -> RenderSong {
    let mut song = hosted(seed);
    let kinds: Vec<_> = song.clips.iter().map(|clip| clip.kind).collect();
    let modes = [LaunchMode::Trigger, LaunchMode::Gate, LaunchMode::Toggle];
    song.performance.enabled = seed % 7 != 6;
    song.performance.quantize = LaunchQuantize::Beat;
    for track in 0..MAX_LAUNCH_LANES as u32 + 4 {
        for scene in 0..3 {
            let at = track as usize + usize::from(scene);
            song.performance.slots.push(RenderLaunchSlot {
                track: PlaylistTrackId(track),
                scene,
                mode: modes[at % modes.len()],
                muted: at % 11 == 10,
                content: if scene == 2 {
                    RenderLaunchContent::Stop
                } else {
                    RenderLaunchContent::Clip {
                        kind: kinds[(at * 5 + seed as usize) % kinds.len()],
                        length: Tick(48 + 36 * (at as u64 % 9)),
                    }
                },
            });
        }
    }
    song
}

#[test]
fn launching_clips_does_not_allocate() {
    let (mut renderer, mut handle) = Renderer::new(DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES);
    let mut block = vec![0.0_f32; DEFAULT_BUFFER_FRAMES as usize * 2];
    for install in installs() {
        handle.send(install).expect("queue");
    }
    handle
        .send(EngineCommand::SwapSong(Box::new(launchable(0))))
        .expect("queue");
    let mut heard = 0_usize;
    let mut ended = 0;
    for step in 0..4_000 {
        let slot = LaunchTarget::Slot {
            track: PlaylistTrackId((step as u32 * 7) % (MAX_LAUNCH_LANES as u32 + 4)),
            scene: (step % 3) as u8,
        };
        let command = match step % 16 {
            0 => Some(EngineCommand::Launch {
                target: LaunchTarget::Scene((step / 16 % 3) as u8),
                quantize: None,
            }),
            2 | 6 | 10 => Some(EngineCommand::Launch {
                target: slot,
                quantize: Some(LaunchQuantize::Off),
            }),
            4 | 12 => Some(EngineCommand::ReleaseLaunch { target: slot }),
            8 if step % 5 == 0 => Some(EngineCommand::StopLaunches {
                track: None,
                quantize: None,
            }),
            9 if step % 7 == 0 => Some(EngineCommand::Stop),
            14 => Some(EngineCommand::SwapSong(Box::new(launchable(
                step as u64 / 16,
            )))),
            _ => None,
        };
        if let Some(command) = command {
            handle.send(command).expect("queue");
        }
        assert_no_alloc(|| renderer.render(&mut block));
        heard += usize::from(block.iter().any(|sample| *sample != 0.0));
        ended = handle.latest_state().launch.ended_count;
        handle.collect_garbage();
    }
    assert!(heard > 1_000, "the grid was mostly silent: {heard}");
    assert!(ended > 100, "few launches ended: {ended}");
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
    song.mixer[0].effects[0] = Some(RenderEffect::on(EFFECT_SLOT, 1.0));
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

/// An effect that passes audio through and reports a long latency.
struct Reported(u32);

impl studio_plugin::Processor for Reported {
    fn prepare(&mut self, _: &ProcessSetup) {}
    fn reset(&mut self) {}
    fn process(&mut self, block: &mut studio_plugin::ProcessBlock<'_>) {
        for (output, input) in block.outputs.iter_mut().zip(block.inputs) {
            output.copy_from_slice(input);
        }
    }
    fn set_param(&mut self, _: ParamId, _: f64) {}
    fn latency(&self) -> u32 {
        self.0
    }
}

#[test]
fn growing_and_shrinking_delay_lines_does_not_allocate_on_the_audio_thread() {
    let (mut renderer, mut handle) = Renderer::new(DEFAULT_SAMPLE_RATE, MAX_BLOCK_FRAMES);
    let mut block = vec![0.0_f32; DEFAULT_BUFFER_FRAMES as usize * 2];
    let mut song = song(4, 0);
    // Half wet, so the dry signal gets a delay line too.
    song.mixer[1].effects[0] = Some(RenderEffect::on(EFFECT_SLOT, 0.5));
    for command in [
        EngineCommand::InstallProcessor {
            slot: EFFECT_SLOT,
            processor: ProcessorBox(Box::new(Reported(10_000))),
        },
        EngineCommand::SwapSong(Box::new(song)),
        EngineCommand::Play,
    ] {
        handle.send(command).expect("queue");
    }
    for step in 0..32 {
        if step == 16 {
            // Shrinks the lines again.
            handle
                .send(EngineCommand::RemoveProcessor { slot: EFFECT_SLOT })
                .expect("queue");
        }
        assert_no_alloc(|| renderer.render(&mut block));
        handle.collect_garbage();
    }
    assert!(block.iter().any(|sample| *sample != 0.0));
}

/// Hands its callbacks to the test instead of a device.
#[derive(Default)]
struct Captured(std::sync::Mutex<Option<studio_engine::StreamCallbacks>>);

impl studio_engine::OutputBackend for Captured {
    fn open(
        &self,
        config: &studio_engine::EngineConfig,
        connect: studio_engine::Connect<'_>,
    ) -> Result<studio_engine::OutputStream, studio_engine::EngineError> {
        let format = studio_engine::StreamFormat {
            sample_rate: config.preferred_sample_rate,
            channels: 6,
            device_name: None,
        };
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(connect(&format));
        Ok(Box::new(()))
    }

    fn devices(&self) -> Result<Vec<studio_engine::DeviceInfo>, studio_engine::EngineError> {
        Ok(Vec::new())
    }
}

/// The panic guard, channel spreading and event reports around the renderer.
#[test]
fn the_device_callback_does_not_allocate() {
    use studio_engine::{AudioEngine, EngineConfig, StreamEvent, StreamFault};

    let backend = Captured::default();
    let (_engine, mut handle) = AudioEngine::start_on(&backend, &EngineConfig::default()).unwrap();
    let mut callbacks = backend.0.lock().unwrap().take().unwrap();
    handle
        .send(EngineCommand::SwapSong(Box::new(song(CHANNELS, 1))))
        .unwrap();
    handle.send(EngineCommand::Play).unwrap();
    let mut out = vec![0.0_f32; 1_000 * 6];
    for _ in 0..200 {
        assert_no_alloc(|| (callbacks.render)(&mut out, std::time::Instant::now()));
        handle.collect_garbage();
    }
    for event in [
        StreamEvent::Xrun,
        StreamEvent::Rerouted,
        StreamEvent::FormatChanged,
        StreamEvent::DeviceLost,
    ] {
        assert_no_alloc(|| (callbacks.event)(event));
    }
    assert!(handle.latest_state().playing);
    assert_eq!(handle.signals().take_fault(), Some(StreamFault::DeviceLost));
}
