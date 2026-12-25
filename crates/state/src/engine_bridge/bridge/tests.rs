#![allow(clippy::panic, reason = "test")]

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{Entity, TestAppContext};
use studio_core::audio::{LaunchLane, LaunchPlaying, LaunchSpan, LaunchTarget};
use studio_core::{
    Bpm, ClipSource, Edit, EngineCommand, EngineControl, EngineSendError, EngineState,
    LaunchContent, LaunchMode, LaunchQuantize, LaunchSlot, PlayMode, PlaylistTrackId, Tick,
};

use studio_engine::{StreamEvent, StreamFault, StreamSignals};

use super::EngineBridge;
use crate::app_state::AppState;
use crate::engine_bridge::ResumePoint;
use crate::engine_bridge::config::{IDLE_POLL_INTERVAL, STALL_TIMEOUT};
use crate::engine_bridge::{learn_launch_key, press_launch_key, start_launch_learn};
use crate::types::EngineEvent;

/// What the fake engine saw and what it will report.
#[derive(Default)]
pub(crate) struct Log {
    pub(crate) commands: Vec<EngineCommand>,
    pub(crate) state: EngineState,
    pub(crate) full: bool,
    pub(crate) collected: usize,
}

pub(crate) struct FakeEngine {
    log: Rc<RefCell<Log>>,
    state: EngineState,
}

impl EngineControl for FakeEngine {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError> {
        let mut log = self.log.borrow_mut();
        if log.full {
            return Err(EngineSendError::QueueFull);
        }
        log.commands.push(command);
        Ok(())
    }

    fn latest_state(&mut self) -> &EngineState {
        self.state.clone_from(&self.log.borrow().state);
        &self.state
    }

    fn collect_garbage(&mut self) -> usize {
        self.log.borrow_mut().collected += 1;
        0
    }
}

/// Stores wired to a fake engine, plus its log.
pub(crate) fn setup(cx: &mut TestAppContext) -> Rc<RefCell<Log>> {
    let log = Rc::new(RefCell::new(Log::default()));
    let engine = FakeEngine {
        log: log.clone(),
        state: EngineState::default(),
    };
    studio_utils::paths::isolate_config_dir();
    cx.update(|cx| AppState::init(cx, Some(Box::new(engine))));
    log
}

fn bridge(cx: &mut TestAppContext) -> Entity<EngineBridge> {
    cx.update(|cx| AppState::global(cx).engine.clone())
}

fn wait(cx: &mut TestAppContext) {
    cx.executor().advance_clock(IDLE_POLL_INTERVAL * 2);
    cx.run_until_parked();
}

fn swaps(log: &Rc<RefCell<Log>>) -> usize {
    log.borrow()
        .commands
        .iter()
        .filter(|command| matches!(command, EngineCommand::SwapSong(_)))
        .count()
}

fn set_tempo(cx: &mut TestAppContext, bpm: f64) {
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| {
            project
                .apply(Edit::SetTempo { tempo: Bpm(bpm) }, cx)
                .unwrap();
        });
    });
}

#[gpui::test]
fn the_first_tick_sends_the_song_and_transport(cx: &mut TestAppContext) {
    let log = setup(cx);
    wait(cx);
    let commands = &log.borrow().commands;
    assert!(matches!(commands[0], EngineCommand::SwapSong(_)));
    assert_eq!(
        commands[1..],
        [
            EngineCommand::SetPlayMode(PlayMode::Pattern),
            EngineCommand::SetCurrentPattern(0)
        ]
    );
}

#[gpui::test]
fn a_burst_of_edits_compiles_once(cx: &mut TestAppContext) {
    let log = setup(cx);
    wait(cx);
    for bpm in [90.0, 100.0, 110.0] {
        set_tempo(cx, bpm);
    }
    wait(cx);
    assert_eq!(swaps(&log), 2);
    assert!(matches!(
        log.borrow().commands.last(),
        Some(EngineCommand::SwapSong(song)) if song.tempo == Bpm(110.0)
    ));
}

#[gpui::test]
fn a_full_queue_is_counted_and_retried(cx: &mut TestAppContext) {
    let log = setup(cx);
    log.borrow_mut().full = true;
    wait(cx);
    let bridge = bridge(cx);
    bridge.update(cx, |bridge, _| bridge.send(EngineCommand::Play));
    assert!(bridge.read_with(cx, |bridge, _| bridge.dropped_commands()) > 0);
    log.borrow_mut().full = false;
    wait(cx);
    assert_eq!(swaps(&log), 1);
}

#[gpui::test]
fn workspace_changes_reach_the_engine(cx: &mut TestAppContext) {
    let log = setup(cx);
    wait(cx);
    log.borrow_mut().commands.clear();
    cx.update(|cx| {
        let workspace = AppState::global(cx).workspace.clone();
        workspace.update(cx, |workspace, cx| {
            workspace.set_play_mode(PlayMode::Song, cx);
        });
    });
    cx.run_until_parked();
    assert_eq!(
        log.borrow().commands,
        [EngineCommand::SetPlayMode(PlayMode::Song)]
    );
}

#[gpui::test]
fn state_changes_become_events(cx: &mut TestAppContext) {
    let log = setup(cx);
    wait(cx);
    let bridge = bridge(cx);
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    cx.update(|cx| {
        cx.subscribe(&bridge, move |_, event: &EngineEvent, _| {
            seen.borrow_mut().push(event.clone());
        })
        .detach();
    });
    wait(cx);
    assert!(events.borrow().is_empty(), "idle emits nothing");

    log.borrow_mut().state.playing = true;
    log.borrow_mut().state.playhead = Tick(7);
    log.borrow_mut().state.meters[0].left = 0.5;
    wait(cx);
    assert_eq!(
        *events.borrow(),
        [
            EngineEvent::TransportChanged,
            EngineEvent::PlayheadMoved,
            EngineEvent::MetersUpdated
        ]
    );
    assert_eq!(
        bridge.read_with(cx, |bridge, _| bridge.state().playhead),
        Tick(7)
    );
}

fn faults(cx: &mut TestAppContext) -> Rc<RefCell<Vec<EngineEvent>>> {
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    let bridge = bridge(cx);
    cx.update(|cx| {
        cx.subscribe(&bridge, move |_, event: &EngineEvent, _| {
            if matches!(
                event,
                EngineEvent::DeviceFault(_) | EngineEvent::DeviceRerouted
            ) {
                seen.borrow_mut().push(event.clone());
            }
        })
        .detach();
    });
    events
}

#[gpui::test]
fn stream_faults_and_rate_are_reported(cx: &mut TestAppContext) {
    setup(cx);
    let bridge = bridge(cx);
    let events = faults(cx);
    let signals = Arc::new(StreamSignals::default());
    signals.report(StreamEvent::DeviceLost);
    signals.report(StreamEvent::Rerouted);
    bridge.update(cx, |bridge, _| {
        bridge.set_sample_rate(44_100);
        bridge.set_stream_signals(signals);
    });
    wait(cx);
    wait(cx);
    assert_eq!(
        *events.borrow(),
        [
            EngineEvent::DeviceRerouted,
            EngineEvent::DeviceFault(StreamFault::DeviceLost)
        ]
    );
    assert_eq!(
        bridge.read_with(cx, |bridge, _| bridge.sample_rate()),
        44_100
    );
}

#[gpui::test]
fn a_device_that_stops_asking_for_audio_is_reported_once(cx: &mut TestAppContext) {
    let log = setup(cx);
    let bridge = bridge(cx);
    let events = faults(cx);
    bridge.update(cx, |bridge, _| {
        bridge.set_stream_signals(Arc::default());
    });
    // The clock of the last callback is real time, so it is set back.
    let stall = |bridge: &mut EngineBridge| {
        bridge.last_callback = Instant::now().checked_sub(STALL_TIMEOUT);
    };
    wait(cx);
    assert!(events.borrow().is_empty());
    bridge.update(cx, |bridge, _| stall(bridge));
    wait(cx);
    wait(cx);
    let stalled = EngineEvent::DeviceFault(StreamFault::Stalled);
    assert_eq!(*events.borrow(), std::slice::from_ref(&stalled));

    // It may come back by itself and stall again.
    log.borrow_mut().state.callbacks += 1;
    wait(cx);
    bridge.update(cx, |bridge, _| stall(bridge));
    wait(cx);
    assert_eq!(*events.borrow(), [stalled.clone(), stalled]);
}

fn replace(cx: &mut TestAppContext) -> Rc<RefCell<Log>> {
    let log = Rc::new(RefCell::new(Log::default()));
    let engine = FakeEngine {
        log: log.clone(),
        state: EngineState::default(),
    };
    bridge(cx).update(cx, |bridge, cx| bridge.replace_engine(Box::new(engine), cx));
    log
}

#[gpui::test]
fn playback_goes_on_where_it_was_after_an_engine_swap(cx: &mut TestAppContext) {
    let log = setup(cx);
    {
        let state = &mut log.borrow_mut().state;
        state.playing = true;
        state.playhead = Tick(500);
        state.xruns = 2;
        state.callbacks = 9;
    }
    wait(cx);
    let bridge = bridge(cx);
    let point = bridge.update(cx, |bridge, cx| bridge.detach_engine(cx));
    assert_eq!(
        point,
        ResumePoint {
            position: Tick(500),
            playing: true
        }
    );
    // Without an engine the playhead stays put and nothing plays.
    bridge.read_with(cx, |bridge, _| {
        assert!(!bridge.state().playing);
        assert_eq!(bridge.state().playhead, Tick(500));
        assert_eq!(bridge.xruns(), 2);
        assert!(!bridge.health().attached);
    });

    let new = replace(cx);
    new.borrow_mut().state.xruns = 1;
    bridge.update(cx, |bridge, _| bridge.resume_at(point));
    wait(cx);
    let commands: Vec<_> = new.borrow().commands.iter().map(kind).collect();
    assert_eq!(commands, ["song", "mode", "pattern", "position", "play"]);
    assert_eq!(
        new.borrow().commands[3],
        EngineCommand::SetPosition(Tick(500))
    );
    // Until the engine has run, a second loss still knows the position.
    bridge.read_with(cx, |bridge, _| {
        assert_eq!(bridge.state().playhead, Tick(500));
        assert_eq!(bridge.xruns(), 3);
    });
    assert_eq!(
        bridge.update(cx, |bridge, cx| bridge.detach_engine(cx)),
        point
    );
}

#[gpui::test]
fn stopping_cancels_a_resume(cx: &mut TestAppContext) {
    let log = setup(cx);
    log.borrow_mut().full = true;
    let bridge = bridge(cx);
    bridge.update(cx, |bridge, _| {
        bridge.resume_at(ResumePoint {
            position: Tick(500),
            playing: true,
        });
    });
    wait(cx);
    bridge.update(cx, |bridge, _| bridge.send(EngineCommand::Stop));
    log.borrow_mut().full = false;
    wait(cx);
    assert!(!log.borrow().commands.contains(&EngineCommand::Play));
}

/// A short name for the commands an engine swap sends.
fn kind(command: &EngineCommand) -> &'static str {
    match command {
        EngineCommand::SwapSong(_) => "song",
        EngineCommand::SetPlayMode(_) => "mode",
        EngineCommand::SetCurrentPattern(_) => "pattern",
        EngineCommand::SetPosition(_) => "position",
        EngineCommand::Play => "play",
        _ => "other",
    }
}

#[gpui::test]
fn a_replaced_engine_gets_the_song_and_transport(cx: &mut TestAppContext) {
    let old = setup(cx);
    wait(cx);
    old.borrow_mut().commands.clear();
    let new = replace(cx);
    wait(cx);
    assert!(old.borrow().commands.is_empty());
    assert_eq!(swaps(&new), 1);
    assert_eq!(new.borrow().commands.len(), 3);
}

fn apply(cx: &mut TestAppContext, edit: Edit) {
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| project.apply(edit, cx).unwrap());
    });
}

fn processor_commands(log: &Rc<RefCell<Log>>) -> Vec<String> {
    log.borrow()
        .commands
        .iter()
        .filter_map(|command| match command {
            EngineCommand::InstallProcessor { slot, .. } => Some(format!("install {slot}")),
            EngineCommand::RemoveProcessor { slot } => Some(format!("remove {slot}")),
            EngineCommand::SetProcessorParam { slot, param, value } => {
                Some(format!("param {slot} {} {value}", param.0))
            }
            EngineCommand::SwapSong(song) => Some(format!(
                "song {:?}",
                song.channels.last().and_then(|channel| channel.instrument)
            )),
            _ => None,
        })
        .collect()
}

#[gpui::test]
fn instruments_are_installed_before_the_song_and_follow_undo(cx: &mut TestAppContext) {
    use studio_core::{Channel, ProcessorKey};
    use studio_plugin::{ParamId, ProcessorConfig, ProcessorId, builtin};

    let log = setup(cx);
    wait(cx);
    log.borrow_mut().commands.clear();
    let id = cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, _| store.allocate_channel_id())
    });
    let synth = ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID));
    let index = cx.update(|cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .channels
            .len()
    });
    apply(
        cx,
        Edit::AddChannel {
            channel: Channel::instrument(id, "Synth", synth),
            index,
        },
    );
    wait(cx);
    assert_eq!(processor_commands(&log), ["install 0", "song Some(0)"]);
    let key = ProcessorKey::Channel(id);
    assert!(bridge(cx).read_with(cx, |bridge, _| {
        bridge.processors().controller(key).is_some()
    }));

    log.borrow_mut().commands.clear();
    let cutoff = ParamId(5);
    apply(
        cx,
        Edit::SetProcessorParam {
            target: key,
            param: cutoff,
            value: Some(500.0),
        },
    );
    wait(cx);
    assert_eq!(processor_commands(&log), ["param 0 5 500", "song Some(0)"]);

    log.borrow_mut().commands.clear();
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| project.undo(cx));
    });
    wait(cx);
    assert_eq!(processor_commands(&log), ["param 0 5 4000", "song Some(0)"]);

    log.borrow_mut().commands.clear();
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| project.undo(cx));
    });
    wait(cx);
    assert_eq!(processor_commands(&log), ["remove 0", "song None"]);
}

#[gpui::test]
fn a_removal_lost_to_a_full_queue_is_sent_again(cx: &mut TestAppContext) {
    use studio_core::Channel;
    use studio_plugin::{ProcessorConfig, ProcessorId, builtin};

    let log = setup(cx);
    wait(cx);
    let (id, index) = cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, _| {
            (store.allocate_channel_id(), store.project().channels.len())
        })
    });
    let synth = ProcessorConfig::new(ProcessorId::new(builtin::SYNTH_ID));
    apply(
        cx,
        Edit::AddChannel {
            channel: Channel::instrument(id, "Synth", synth),
            index,
        },
    );
    wait(cx);

    log.borrow_mut().full = true;
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| project.undo(cx));
    });
    wait(cx);
    log.borrow_mut().full = false;
    log.borrow_mut().commands.clear();
    wait(cx);
    assert_eq!(processor_commands(&log), ["remove 0", "song None"]);
}

/// Performance mode with one slot for the first pattern on the first track.
/// Returns that track.
fn launch_grid(cx: &mut TestAppContext, length: Option<Tick>) -> PlaylistTrackId {
    let (track, pattern) = cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        (project.playlist.tracks[0].id, project.patterns[0].id)
    });
    apply(
        cx,
        Edit::SetLaunchSlot {
            track,
            scene: 0,
            slot: Some(LaunchSlot {
                track,
                scene: 0,
                content: LaunchContent::Clip {
                    source: ClipSource::Pattern {
                        pattern,
                        offset: Tick::ZERO,
                    },
                    length,
                },
                mode: LaunchMode::Trigger,
                key: None,
            }),
        },
    );
    apply(
        cx,
        Edit::SetPerformance {
            enabled: true,
            quantize: LaunchQuantize::Bar,
        },
    );
    track
}

fn recorded(cx: &mut TestAppContext) -> Vec<(u64, u64, u64)> {
    cx.update(|cx| {
        let project = AppState::global(cx).project.read(cx).project();
        let clips = project.playlist.clips.iter();
        clips
            .map(|clip| match clip.source {
                ClipSource::Pattern { offset, .. } => (clip.start.0, clip.length.0, offset.0),
                _ => panic!("not a pattern"),
            })
            .collect()
    })
}

#[gpui::test]
fn launches_reach_the_engine_after_the_grid_and_only_while_it_is_on(cx: &mut TestAppContext) {
    let log = setup(cx);
    let bridge = bridge(cx);
    let target = LaunchTarget::Scene(0);
    assert!(!bridge.update(cx, |bridge, cx| bridge.launch(target, None, cx)));
    launch_grid(cx, None);
    assert!(bridge.update(cx, |bridge, cx| bridge.launch(target, None, cx)));
    let commands = &log.borrow().commands;
    let swap = commands.iter().position(
        |command| matches!(command, EngineCommand::SwapSong(song) if song.performance.enabled),
    );
    let launch = commands
        .iter()
        .position(|command| matches!(command, EngineCommand::Launch { .. }));
    assert!(swap.is_some() && swap < launch);
}

#[gpui::test]
fn recorded_launches_become_clips_in_one_undo_step(cx: &mut TestAppContext) {
    let log = setup(cx);
    let track = launch_grid(cx, None);
    let bridge = bridge(cx);
    wait(cx);
    // Already looping when the take starts, partway through its second bar.
    let playing = |scene, start, pass| LaunchLane {
        track,
        playing: Some(LaunchPlaying {
            scene,
            start: Tick(start),
            pass: Tick(pass),
            length: Tick(384),
        }),
        queued: None,
    };
    {
        let state = &mut log.borrow_mut().state;
        state.playing = true;
        state.playhead = Tick(480);
        state.launch.lanes[0] = Some(playing(0, 0, 384));
    }
    wait(cx);
    bridge.update(cx, |bridge, cx| bridge.record_launches(true, cx));
    {
        let state = &mut log.borrow_mut().state;
        state.launch.ended[0] = LaunchSpan {
            track,
            scene: 0,
            start: Tick(0),
            end: Tick(768),
            length: Tick(384),
        };
        state.launch.ended_count = 1;
        state.launch.lanes[0] = Some(playing(0, 1_152, 1_152));
        state.playhead = Tick(1_300);
    }
    wait(cx);
    assert_eq!(recorded(cx), [], "nothing is written during the take");
    let added = bridge.update(cx, |bridge, cx| bridge.record_launches(false, cx));
    assert_eq!(added.len(), 2);
    assert_eq!(recorded(cx), [(480, 288, 96), (1_152, 148, 0)]);
    cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| project.undo(cx));
    });
    assert_eq!(recorded(cx), []);
}

#[gpui::test]
fn stopping_ends_the_take_and_odd_loops_become_one_clip_per_pass(cx: &mut TestAppContext) {
    let log = setup(cx);
    // The pattern is a bar long, so a half bar loop cannot be one clip.
    let track = launch_grid(cx, Some(Tick(192)));
    let bridge = bridge(cx);
    log.borrow_mut().state.playing = true;
    wait(cx);
    bridge.update(cx, |bridge, cx| bridge.record_launches(true, cx));
    // A slot cleared before the stop is still recorded.
    wait(cx);
    apply(
        cx,
        Edit::SetLaunchSlot {
            track,
            scene: 0,
            slot: None,
        },
    );
    {
        let state = &mut log.borrow_mut().state;
        state.playing = false;
        state.launch.ended[0] = LaunchSpan {
            track,
            scene: 0,
            start: Tick(0),
            end: Tick(480),
            length: Tick(192),
        };
        state.launch.ended_count = 1;
    }
    wait(cx);
    assert!(!bridge.read_with(cx, |bridge, _| bridge.recording_launches()));
    assert_eq!(recorded(cx), [(0, 192, 0), (192, 192, 0), (384, 96, 0)]);
}

#[gpui::test]
fn a_learned_midi_key_presses_its_slot_only_in_performance_mode(cx: &mut TestAppContext) {
    let log = setup(cx);
    let track = launch_grid(cx, None);
    let target = LaunchTarget::Slot { track, scene: 0 };
    cx.update(|cx| {
        assert!(!learn_launch_key(36, cx), "no slot waits for a key");
        start_launch_learn(track, 0, cx);
        assert!(learn_launch_key(36, cx));
        assert!(!learn_launch_key(37, cx), "one key ends the learning");
        assert_eq!(press_launch_key(37, cx), None);
        assert_eq!(press_launch_key(36, cx), Some(target));
    });
    let launches = |log: &Rc<RefCell<Log>>| {
        let commands = &log.borrow().commands;
        let sent = commands.iter();
        sent.filter(|command| matches!(command, EngineCommand::Launch { .. }))
            .count()
    };
    assert_eq!(launches(&log), 1);
    apply(
        cx,
        Edit::SetPerformance {
            enabled: false,
            quantize: LaunchQuantize::Bar,
        },
    );
    cx.update(|cx| assert_eq!(press_launch_key(36, cx), None));
    assert_eq!(launches(&log), 1);
}

fn write_tone(path: &std::path::Path) {
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 48_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut wav = hound::WavWriter::create(path, spec).unwrap();
    for frame in 0..9_600 {
        wav.write_sample(((frame as f32 * 0.05).sin() * 9_000.0) as i16)
            .unwrap();
    }
    wav.finalize().unwrap();
}

#[gpui::test]
fn a_file_is_analyzed_in_the_background_and_the_last_one_asked_for_wins(cx: &mut TestAppContext) {
    use studio_core::{Channel, ProcessorKey};
    use studio_plugin::builtin::{FILAMENT_ID, set_resynthesis};
    use studio_plugin::{ProcessorConfig, ProcessorId};

    let dir = tempfile::tempdir().unwrap();
    let [first, second] = ["first.wav", "second.wav"].map(|name| dir.path().join(name));
    write_tone(&first);
    write_tone(&second);
    let log = setup(cx);
    wait(cx);
    let installs = || {
        let commands = processor_commands(&log);
        let installs = commands.iter().filter(|name| name.starts_with("install"));
        installs.count()
    };

    // An edit that names a file nobody analyzed, as opening a project does.
    let id = cx.update(|cx| {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, _| project.allocate_channel_id())
    });
    let mut config = ProcessorConfig::new(ProcessorId::new(FILAMENT_ID));
    set_resynthesis(&mut config.state, &first);
    apply(
        cx,
        Edit::AddChannel {
            channel: Channel::instrument(id, "Filament", config),
            index: 0,
        },
    );
    bridge(cx).update(cx, |bridge, cx| {
        bridge.tick(cx);
        assert_eq!(bridge.analysis_progress(&first), Some(0.0));
    });
    assert_eq!(installs(), 0, "nothing to play yet");
    wait(cx);
    wait(cx);
    assert!(!bridge(cx).read_with(cx, |bridge, _| bridge.analyzing()));
    assert_eq!(installs(), 1);

    let key = ProcessorKey::Channel(id);
    let done = Rc::new(RefCell::new(Vec::new()));
    for path in [&first, &second] {
        let (done, name) = (done.clone(), path.clone());
        bridge(cx).update(cx, |bridge, cx| {
            let done = move |_, _: &mut gpui::App| done.borrow_mut().push(name);
            bridge.analyze_for(key, path.clone(), done, cx);
        });
    }
    wait(cx);
    assert_eq!(*done.borrow(), [second]);
}

/// A song with more stretched clips than the cache keeps idle still stretches
/// them in the background, and is sent once with all of them.
#[gpui::test]
fn many_stretched_clips_are_prepared_before_the_song_is_sent(cx: &mut TestAppContext) {
    use studio_core::{
        AudioClipParams, Channel, ChannelKind, Clip, ClipStretch, SampleBuffer, SampleId,
    };

    const CLIPS: u32 = 40;
    let log = setup(cx);
    wait(cx);
    let sample = SampleId(91_001);
    let (channel, track) = cx.update(|cx| {
        let state = AppState::global(cx);
        let (project, samples) = (state.project.clone(), state.samples.clone());
        let frames = 9_600;
        let buffer = SampleBuffer {
            sample_rate: 48_000,
            channels: 1,
            frames,
            data: (0..frames).map(|i| (i as f32 * 0.05).sin()).collect(),
        };
        samples.update(cx, |samples, _| {
            samples.pool.insert(sample, Arc::new(buffer))
        });
        project.update(cx, |project, _| {
            (
                project.allocate_channel_id(),
                project.project().playlist.tracks[0].id,
            )
        })
    });
    let mut audio_channel = Channel::sampler(channel, "Loop");
    audio_channel.kind = ChannelKind::AudioClip { sample };
    apply(
        cx,
        Edit::AddChannel {
            channel: audio_channel,
            index: 0,
        },
    );
    let clips = (0..CLIPS)
        .map(|index| Clip {
            id: studio_core::ClipId(10_000 + u64::from(index)),
            track,
            start: Tick(u64::from(index) * 100),
            length: Tick(50),
            source: ClipSource::Audio {
                channel,
                offset_frames: 0,
                audio: AudioClipParams {
                    stretch: ClipStretch::Ratio {
                        ppm: 1_100_000 + index * 1_000,
                    },
                    ..AudioClipParams::default()
                },
            },
            muted: false,
        })
        .collect();
    apply(cx, Edit::AddClips { clips });
    let sent = swaps(&log);
    bridge(cx).update(cx, |bridge, cx| {
        bridge.tick(cx);
        assert!(bridge.stretching.is_some());
    });
    assert_eq!(swaps(&log), sent, "the song waits for its audio");
    wait(cx);
    wait(cx);
    assert_eq!(swaps(&log), sent + 1);
    let buffers = |log: &Rc<RefCell<Log>>| match log.borrow().commands.last() {
        Some(EngineCommand::SwapSong(song)) => song.clip_buffers.clone(),
        other => panic!("expected a song, got {other:?}"),
    };
    let first = buffers(&log);
    assert_eq!(first.len(), CLIPS as usize);
    bridge(cx).read_with(cx, |bridge, _| assert!(bridge.stretched.is_empty()));

    // The next edit reuses them and does not wait.
    set_tempo(cx, 90.0);
    bridge(cx).update(cx, |bridge, cx| {
        bridge.tick(cx);
        assert!(bridge.stretching.is_none());
    });
    assert_eq!(swaps(&log), sent + 2);
    let again = buffers(&log);
    assert!(first.iter().zip(&again).all(|(a, b)| Arc::ptr_eq(a, b)));
}
