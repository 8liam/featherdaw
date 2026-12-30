//! Whole-window frame timing on the dense demo song, headless.
//!
//! Opens `assets/demo/black-ice.osp` in the real workspace with the
//! playlist, channel rack, piano roll and mixer shown, then fakes playback:
//! every 16 ms tick moves the playhead and the meters, the engine bridge
//! polls, the views it notifies re-render and the window draws. The last
//! phases add mouse wheel scrolling and zooming over the playlist, then the
//! engine stops: `idle` times ticks where nothing changes, and `overlay`
//! ticks where only the layer above the workspace does, as while a tooltip
//! fades in. `drag` runs before them: the piano roll goes round over the
//! other panels by its title bar, one mouse move for each frame.
//!
//! `frame` is the debug overlay's probe: root render to the end of paint,
//! the same span `--debug-overlay` reports. `tick` is all UI thread work of
//! one 16 ms tick (bridge poll, events, render, layout, paint). Nothing
//! reaches a GPU, so presenting is not counted.
//!
//! Run in release:
//! `cargo test -p featherdaw --release frame_bench -- --ignored --nocapture`
//! Set `FRAME_BENCH_PHASE=play` to run one phase, and `FRAME_BENCH_PLUGINS=1`
//! to have three plugin panels open in all of them, their processors fed with
//! a moving tone so that every display moves.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui::{ScrollDelta, ScrollEvent};
use studio_core::config::{MAX_CHANNELS, MAX_MIXER_TRACKS, PPQ};
use studio_core::{StereoPeak, Tick};
use studio_panels::ParamEditor;
use studio_plugin::{ProcessBlock, Processor, TransportInfo};
use studio_state::ChannelSelection;

use super::window_shot::add_plugin;
use super::*;

const DENSE_DEMO: &str = "../../assets/demo/black-ice.osp";
/// One display frame at 60 Hz, the engine bridge's active poll interval.
const TICK: Duration = Duration::from_millis(16);
/// Ticks of each phase: 20 s of playback, then 5 s each of scrolling and zooming.
const PLAY_TICKS: usize = 1250;
const SCROLL_TICKS: usize = 312;
const ZOOM_TICKS: usize = 312;
/// 5 s with the engine stopped and nothing changing.
const IDLE_TICKS: usize = 312;
/// Five times round with a panel.
const DRAG_TICKS: usize = 600;
const DRAG_ROUND: usize = 120;
/// How far the panel goes to each side of where it was, in pixels.
const DRAG_RADIUS: f32 = 60.0;
/// Corner of the area panels float in. A release build does not record it.
const DESK_CORNER: (f32, f32) = (218.0, 84.0);
const DRAG_PHASE: &str = "drag";
const IDLE_PHASE: &str = "idle";
const OVERLAY_PHASE: &str = "overlay";
/// Names the one phase to run, so a whole-process counter measures it alone.
const PHASE_ENV: &str = "FRAME_BENCH_PHASE";
/// Opens the plugin panels.
const PLUGINS_ENV: &str = "FRAME_BENCH_PLUGINS";
/// Two effects with displays that move with the sound, and the synth in front.
const PLUGINS: [&str; 3] = ["openstudio.eq", "openstudio.compressor", "openstudio.synth"];
/// Frames of audio per tick, at 48 kHz, in blocks of `BLOCK_FRAMES`.
const BLOCK_FRAMES: usize = 256;
const BLOCKS_PER_TICK: usize = 3;
/// Ticks the engine bridge needs to install a processor.
const POLLS: usize = 4;
/// Ticks before the wheel turns the other way, so the view stays in range.
const WHEEL_SWING: usize = 30;
/// Wheel step in pixels.
const WHEEL_STEP: f32 = 24.0;
/// Over the playlist, right of every floating panel at 1440 by 900.
const PLAYLIST_POINT: (f32, f32) = (1350.0, 600.0);
/// Tempo the fake playhead moves at, in beats per minute.
const FAKE_BPM: f64 = 140.0;
const SECONDS_PER_MINUTE: f64 = 60.0;
const MS_PER_SECOND: f64 = 1000.0;
const PERCENTILES: [usize; 3] = [50, 95, 99];

/// Engine whose state the bench moves by hand.
struct Playback {
    shared: Rc<RefCell<EngineState>>,
    snapshot: EngineState,
    plugins: Rc<RefCell<Plugins>>,
}

/// Processors of the open panels, which no audio thread runs here.
#[derive(Default)]
struct Plugins {
    /// Whether processors installed now are kept.
    keep: bool,
    running: HashMap<u32, Box<dyn Processor>>,
}

impl Plugins {
    /// Plays a tone that wanders and swells, `step` ticks in.
    fn process(&mut self, step: u64) {
        let swell = (step as f32 * 0.13).sin().abs();
        let pitch = 0.02 + 0.2 * (step as f32 * 0.05).sin().abs();
        let input: [f32; BLOCK_FRAMES] =
            std::array::from_fn(|frame| (frame as f32 * pitch).sin() * swell);
        for processor in self.running.values_mut() {
            for _ in 0..BLOCKS_PER_TICK {
                let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
                processor.process(&mut ProcessBlock {
                    frames: BLOCK_FRAMES,
                    inputs: [&input, &input],
                    outputs: [&mut left, &mut right],
                    sidechain: None,
                    events: &[],
                    transport: TransportInfo::default(),
                });
            }
        }
    }
}

impl EngineControl for Playback {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError> {
        let mut state = self.shared.borrow_mut();
        match command {
            EngineCommand::Play => state.playing = true,
            EngineCommand::Stop | EngineCommand::Pause => state.playing = false,
            EngineCommand::InstallProcessor { slot, processor } => {
                let mut plugins = self.plugins.borrow_mut();
                if plugins.keep {
                    plugins.running.insert(slot, processor.0);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn latest_state(&mut self) -> &EngineState {
        self.snapshot.clone_from(&self.shared.borrow());
        &self.snapshot
    }

    fn collect_garbage(&mut self) -> usize {
        0
    }
}

/// Samples of one phase, in milliseconds.
#[derive(Default)]
struct Phase {
    frames: Vec<f64>,
    ticks: Vec<f64>,
}

fn percentile(sorted: &[f64], percent: usize) -> f64 {
    if sorted.is_empty() {
        return 0.0;
    }
    let rank = (sorted.len() * percent).div_ceil(100).saturating_sub(1);
    sorted[rank.min(sorted.len() - 1)]
}

fn describe(samples: &mut [f64]) -> String {
    samples.sort_unstable_by(f64::total_cmp);
    let [p50, p95, p99] = PERCENTILES.map(|percent| percentile(samples, percent));
    let max = samples.last().copied().unwrap_or_default();
    format!(
        "n={} p50={p50:.3} p95={p95:.3} p99={p99:.3} max={max:.3}",
        samples.len()
    )
}

fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * MS_PER_SECOND
}

struct Bench<'a> {
    workspace: Entity<Workspace>,
    engine: Rc<RefCell<EngineState>>,
    plugins: Rc<RefCell<Plugins>>,
    cx: &'a mut VisualTestContext,
    step: u64,
}

impl Bench<'_> {
    fn open(cx: &mut TestAppContext) -> Bench<'_> {
        let engine = Rc::new(RefCell::new(EngineState::default()));
        let plugins = Rc::new(RefCell::new(Plugins::default()));
        let control = Playback {
            shared: engine.clone(),
            snapshot: EngineState::default(),
            plugins: plugins.clone(),
        };
        let (workspace, cx) = launch_window(cx, Box::new(control));
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(DENSE_DEMO);
        cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.open_then(path, false, None, window, cx));
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let state = AppState::global(cx);
            let project = state.project.read(cx).project();
            // The piano roll shows the busiest lane, as in the editor benches.
            let busiest = project
                .patterns
                .iter()
                .flat_map(|pattern| pattern.lanes.iter().map(move |lane| (pattern.id, lane)))
                .max_by_key(|(_, lane)| lane.notes.len())
                .map(|(pattern, lane)| (pattern, lane.channel));
            state.workspace.clone().update(cx, |workspace, cx| {
                for kind in [
                    PanelKind::Playlist,
                    PanelKind::ChannelRack,
                    PanelKind::PianoRoll,
                    PanelKind::Mixer,
                ] {
                    workspace.set_panel_visible(kind, true, cx);
                }
                if let Some((pattern, channel)) = busiest {
                    workspace.set_current_pattern(pattern, cx);
                    workspace.set_selected_channels(ChannelSelection::from_slice(&[channel]), cx);
                }
                workspace.set_play_mode(PlayMode::Song, cx);
            });
        });
        cx.run_until_parked();
        let mut bench = Bench {
            workspace,
            engine,
            plugins,
            cx,
            step: 0,
        };
        if std::env::var_os(PLUGINS_ENV).is_some() {
            bench.open_plugins();
        }
        {
            let mut state = bench.engine.borrow_mut();
            state.playing = true;
            state.mode = PlayMode::Song;
        }
        bench.tick();
        bench
    }

    fn open_plugins(&mut self) {
        // The song's own processors come first, and stay out of this.
        for _ in 0..POLLS {
            self.tick();
        }
        self.plugins.borrow_mut().keep = true;
        for id in PLUGINS {
            self.cx.update(|_, cx| {
                let (key, name) = add_plugin(id, cx);
                ParamEditor::open(key, name, cx);
            });
            // Its instance exists after a poll of the engine bridge.
            for _ in 0..POLLS {
                self.tick();
            }
        }
        let open = self
            .workspace
            .read_with(self.cx, |this, _| this.plugins.iter().all(|it| it.placed));
        assert!(open, "a plugin panel did not open");
        assert_eq!(self.plugins.borrow().running.len(), PLUGINS.len());
    }

    /// Moves the playhead and meters one frame on.
    fn advance_engine(&mut self) {
        self.step += 1;
        self.plugins.borrow_mut().process(self.step);
        let ticks_per_frame = FAKE_BPM / SECONDS_PER_MINUTE * f64::from(PPQ) * TICK.as_secs_f64();
        let mut state = self.engine.borrow_mut();
        state.playhead = Tick((self.step as f64 * ticks_per_frame) as u64);
        state.position_seconds = self.step as f64 * TICK.as_secs_f64();
        state.callbacks = self.step;
        // Levels that change every frame, as a busy mix does.
        let phase = self.step as f32;
        for (index, meter) in state.meters.iter_mut().enumerate().take(MAX_MIXER_TRACKS) {
            let level = ((phase + index as f32) * 0.37).sin().abs();
            *meter = StereoPeak {
                left: level,
                right: level * 0.9,
            };
        }
        for (index, rms) in state.rms.iter_mut().enumerate().take(MAX_MIXER_TRACKS) {
            let level = ((phase + index as f32) * 0.37).sin().abs() * 0.5;
            *rms = StereoPeak {
                left: level,
                right: level * 0.9,
            };
        }
        state.loudness = Some(-10.0 + (phase * 0.1).sin());
        for (index, activity) in state
            .channel_activity
            .iter_mut()
            .enumerate()
            .take(MAX_CHANNELS)
        {
            *activity = ((phase + index as f32) * 0.21).cos().abs();
        }
    }

    /// One 16 ms tick. Returns the tick's time and the drawn frame's, if any.
    fn tick(&mut self) -> (Duration, Option<Duration>) {
        let workspace = self.workspace.clone();
        let before = self
            .cx
            .update(|_, cx| workspace.read(cx).overlay.last_frame().0);
        let started = Instant::now();
        self.cx.executor().advance_clock(TICK);
        self.cx.run_until_parked();
        let spent = started.elapsed();
        let (after, cost) = self
            .cx
            .update(|_, cx| workspace.read(cx).overlay.last_frame());
        (spent, cost.filter(|_| after > before))
    }

    fn wheel(&mut self, index: usize, modifiers: Modifiers) {
        let direction = if (index / WHEEL_SWING).is_multiple_of(2) {
            1.0
        } else {
            -1.0
        };
        let position = point(px(PLAYLIST_POINT.0), px(PLAYLIST_POINT.1));
        self.cx.simulate_event(ScrollEvent {
            position,
            delta: ScrollDelta::Pixels(point(
                px(WHEEL_STEP * direction),
                px(WHEEL_STEP * direction),
            )),
            modifiers,
            ..Default::default()
        });
    }

    /// Drags the piano roll in circles. The frame is drawn within the move.
    fn drag(&mut self) -> Phase {
        let workspace = self.workspace.clone();
        // In front, so no other panel covers its title bar.
        self.cx.update(|window, cx| {
            workspace.update(cx, |this, cx| {
                this.set_panel(PanelKind::PianoRoll, true, window, cx);
            });
        });
        self.cx.run_until_parked();
        let place = |cx: &mut VisualTestContext| {
            cx.update(|_, cx| {
                let roll = workspace.read(cx).floating(PanelKind::PianoRoll).unwrap();
                roll.frame.read(cx).geometry()
            })
        };
        let panel = place(self.cx);
        let grab = point(
            px(DESK_CORNER.0 + panel.x + panel.width - TITLE_GRAB_FROM_RIGHT),
            px(DESK_CORNER.1 + panel.y + 12.0),
        );
        let modifiers = Modifiers::default();
        self.cx
            .simulate_mouse_down(grab, MouseButton::Left, modifiers);
        let mut phase = Phase::default();
        for index in 0..DRAG_TICKS {
            let turn = index as f32 / DRAG_ROUND as f32 * std::f32::consts::TAU;
            let at = grab + point(px(turn.sin() * DRAG_RADIUS), px(turn.cos() * DRAG_RADIUS));
            let last = |bench: &mut Self| {
                bench
                    .cx
                    .update(|_, cx| workspace.read(cx).overlay.last_frame())
            };
            let (before, _) = last(self);
            let started = Instant::now();
            self.cx
                .simulate_mouse_move(at, MouseButton::Left, modifiers);
            phase.ticks.push(millis(started.elapsed()));
            let (after, cost) = last(self);
            phase
                .frames
                .extend(cost.filter(|_| after > before).map(millis));
        }
        assert_ne!(place(self.cx), panel, "the press missed the title bar");
        self.cx
            .simulate_mouse_up(grab, MouseButton::Left, modifiers);
        phase
    }

    fn run(&mut self, ticks: usize, wheel: Option<Modifiers>) -> Phase {
        let mut phase = Phase::default();
        for index in 0..ticks {
            self.advance_engine();
            if let Some(modifiers) = wheel {
                self.wheel(index, modifiers);
            }
            let (tick, frame) = self.tick();
            phase.ticks.push(millis(tick));
            phase.frames.extend(frame.map(millis));
        }
        phase
    }
}

#[gpui::test]
#[ignore = "timing bench; run in release"]
fn frame_bench_dense_demo(cx: &mut TestAppContext) {
    let mut bench = Bench::open(cx);
    let secondary = bench.cx.update(|_, cx| Modifiers::secondary_key(cx));
    let only = std::env::var(PHASE_ENV).ok();
    let phases = [
        ("play", PLAY_TICKS, None),
        ("scroll", SCROLL_TICKS, Some(Modifiers::default())),
        ("zoom", ZOOM_TICKS, Some(secondary)),
    ];
    for (name, ticks, wheel) in phases {
        if only.as_deref().is_some_and(|only| only != name) {
            continue;
        }
        let mut phase = bench.run(ticks, wheel);
        assert!(!phase.frames.is_empty(), "{name}: no frames drawn");
        println!(
            "frame_bench {name} frame_ms {}",
            describe(&mut phase.frames)
        );
        println!("frame_bench {name} tick_ms {}", describe(&mut phase.ticks));
    }
    bench.engine.borrow_mut().playing = false;
    // Lets the views settle on the stopped state before timing starts.
    bench.tick();
    if only.as_deref().is_none_or(|only| only == DRAG_PHASE) {
        let mut phase = bench.drag();
        assert!(!phase.frames.is_empty(), "drag: no frames drawn");
        println!("frame_bench drag frame_ms {}", describe(&mut phase.frames));
        println!("frame_bench drag tick_ms {}", describe(&mut phase.ticks));
        bench.tick();
    }
    for name in [IDLE_PHASE, OVERLAY_PHASE] {
        if only.as_deref().is_some_and(|only| only != name) {
            continue;
        }
        let mut ticks = Vec::with_capacity(IDLE_TICKS);
        for _ in 0..IDLE_TICKS {
            let started = Instant::now();
            if name == OVERLAY_PHASE {
                bench.cx.update(|window, cx| {
                    if let Some(root) = window.root::<Root>().flatten() {
                        cx.notify(root.entity_id());
                    }
                });
            }
            bench.tick();
            ticks.push(millis(started.elapsed()));
        }
        println!("frame_bench {name} tick_ms {}", describe(&mut ticks));
    }
}

#[test]
fn percentile_picks_the_nearest_rank() {
    let samples: Vec<f64> = (1..=100).map(f64::from).collect();
    assert_eq!(percentile(&samples, 50), 50.0);
    assert_eq!(percentile(&samples, 99), 99.0);
    assert_eq!(percentile(&samples[..1], 95), 1.0);
    assert_eq!(percentile(&[], 50), 0.0);
}
