use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

use gpui::{AppContext as _, Modifiers, TestAppContext, VisualTestContext, size};
use studio_core::audio::{LaunchLane, LaunchPlaying, LaunchQueued};
use studio_core::{
    EngineCommand, EngineControl, EngineSendError, EngineState, LaunchMode, LaunchQuantize,
};

use super::super::edits::{set_quantize, toggle_power};
use super::super::header::PerformanceHeader;
use super::*;

/// What the fake engine got, and what it reports.
#[derive(Default)]
struct Log {
    commands: Vec<EngineCommand>,
    state: EngineState,
}

struct FakeEngine(Rc<RefCell<Log>>, EngineState);

impl EngineControl for FakeEngine {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError> {
        self.0.borrow_mut().commands.push(command);
        Ok(())
    }

    fn latest_state(&mut self) -> &EngineState {
        self.1.clone_from(&self.0.borrow().state);
        &self.1
    }

    fn collect_garbage(&mut self) -> usize {
        0
    }
}

fn open(cx: &mut TestAppContext) -> (Rc<RefCell<Log>>, PlaylistTrackId, &mut VisualTestContext) {
    let log = Rc::new(RefCell::new(Log::default()));
    let engine = FakeEngine(log.clone(), EngineState::default());
    let track = cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        AppState::init(cx, Some(Box::new(engine)));
        let project = AppState::global(cx).project.read(cx).project();
        project.playlist.tracks[0].id
    });
    let (_, cx) = cx.add_window_view(Performance::new);
    cx.simulate_resize(size(px(900.0), px(460.0)));
    cx.run_until_parked();
    (log, track, cx)
}

fn settle(cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx.debug_bounds(selector).unwrap().center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::default());
}

/// Lets go far from the slot, where the hand may have drifted.
fn release(cx: &mut VisualTestContext) {
    let away = gpui::point(px(2.0), px(2.0));
    cx.simulate_mouse_up(away, MouseButton::Left, Modifiers::default());
}

fn sent(log: &Rc<RefCell<Log>>) -> Vec<EngineCommand> {
    let commands = log.borrow_mut().commands.split_off(0);
    commands
        .into_iter()
        .filter(|command| {
            matches!(
                command,
                EngineCommand::Launch { .. }
                    | EngineCommand::ReleaseLaunch { .. }
                    | EngineCommand::StopLaunches { .. }
            )
        })
        .collect()
}

/// Selector of a slot, scene or progress bar, which `debug_bounds` wants
/// for good.
fn selector(text: String) -> &'static str {
    text.leak()
}

#[gpui::test]
fn slots_fill_launch_and_release(cx: &mut TestAppContext) {
    let (log, track, cx) = open(cx);
    let slot = selector(format!("performance-slot-{}-1", track.0));
    press(cx, slot);
    release(cx);
    let filled = cx.update(|_, cx| slot_at(track, 1, cx)).unwrap();
    assert_eq!(filled.mode, LaunchMode::Trigger);
    assert!(matches!(
        filled.content,
        LaunchContent::Clip {
            source: ClipSource::Pattern { .. },
            length: None
        }
    ));
    press(cx, slot);
    release(cx);
    assert!(sent(&log).is_empty(), "performance mode is off");
    let hinted = cx.update(|_, cx| AppState::global(cx).workspace.read(cx).hint.clone());
    assert_eq!(hinted, OFF_HINT);

    cx.update(|_, cx| toggle_power(cx));
    cx.run_until_parked();
    let target = LaunchTarget::Slot { track, scene: 1 };
    press(cx, slot);
    assert!(matches!(
        sent(&log)[..],
        [EngineCommand::Launch { target: launched, quantize: None }] if launched == target
    ));
    release(cx);
    assert!(matches!(
        sent(&log)[..],
        [EngineCommand::ReleaseLaunch { target: released }] if released == target
    ));

    press(cx, "performance-scene-1");
    release(cx);
    press(cx, "performance-stop-all");
    let stop_all = cx.debug_bounds("performance-stop-all").unwrap().center();
    cx.simulate_mouse_up(stop_all, MouseButton::Left, Modifiers::default());
    assert!(matches!(
        sent(&log)[..],
        [
            EngineCommand::Launch {
                target: LaunchTarget::Scene(1),
                ..
            },
            EngineCommand::ReleaseLaunch {
                target: LaunchTarget::Scene(1)
            },
            EngineCommand::StopLaunches {
                track: None,
                quantize: None
            },
        ]
    ));
}

#[gpui::test]
fn the_playing_slot_shows_how_far_its_loop_is(cx: &mut TestAppContext) {
    let (log, track, cx) = open(cx);
    cx.update(|_, cx| {
        fill(track, 0, LaunchContent::Stop, cx);
        fill(track, 2, LaunchContent::Stop, cx);
        toggle_power(cx);
    });
    let bar = selector(format!("performance-progress-{}-0", track.0));
    let slot = selector(format!("performance-slot-{}-0", track.0));
    settle(cx);
    assert!(cx.debug_bounds(bar).is_none());
    let lane = |start| LaunchLane {
        track,
        playing: Some(LaunchPlaying {
            scene: 0,
            start: Tick::ZERO,
            pass: start,
            length: Tick(384),
        }),
        queued: Some(LaunchQueued {
            scene: Some(2),
            at: Tick(768),
        }),
    };
    {
        let state = &mut log.borrow_mut().state;
        state.playing = true;
        state.playhead = Tick(480);
        state.launch.lanes[0] = Some(lane(Tick(384)));
    }
    settle(cx);
    let inner = cx.debug_bounds(slot).unwrap().size.width - px(2.0 * OUTLINE);
    let quarter = cx.debug_bounds(bar).unwrap().size.width;
    assert!((quarter - inner * 0.25).abs() < px(1.0), "{quarter:?}");
    // Only the playhead moves.
    log.borrow_mut().state.playhead = Tick(576);
    settle(cx);
    let half = cx.debug_bounds(bar).unwrap().size.width;
    assert!((half - inner * 0.5).abs() < px(1.0), "{half:?}");
    let project = cx.update(|_, cx| AppState::global(cx).project.clone());
    let queued = |cells: Vec<Column>| cells[0].cells[2].queued;
    let columns = cx.update(|window, cx| {
        let view = cx.new(|cx| Performance::new(window, cx));
        assert!(!project.read(cx).project().performance.slots.is_empty());
        view.read(cx).columns(0..1, cx)
    });
    assert!(queued(columns));
}

#[gpui::test]
fn only_the_tracks_in_view_are_drawn(cx: &mut TestAppContext) {
    let (_, _, cx) = open(cx);
    let tracks = cx.update(|_, cx| {
        let project = AppState::global(cx).project.read(cx).project();
        project.playlist.tracks.clone()
    });
    // The first frame does not know the width yet.
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    let cell = |index: usize| selector(format!("performance-slot-{}-0", tracks[index].id.0));
    assert!(cx.debug_bounds(cell(0)).is_some());
    assert!(cx.debug_bounds(cell(tracks.len() - 1)).is_none());
}

#[gpui::test]
fn the_header_switches_the_mode_and_grid(cx: &mut TestAppContext) {
    let (_, _, cx) = open(cx);
    let (_, cx) = cx.add_window_view(|_, cx| PerformanceHeader::new(cx));
    cx.run_until_parked();
    let performance = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let project = AppState::global(cx).project.read(cx).project();
            (project.performance.enabled, project.performance.quantize)
        })
    };
    assert_eq!(performance(cx), (false, LaunchQuantize::Bar));
    let power = cx.debug_bounds("performance-power").unwrap().center();
    cx.simulate_click(power, Modifiers::default());
    cx.update(|_, cx| set_quantize(LaunchQuantize::FourBars, cx));
    assert_eq!(performance(cx), (true, LaunchQuantize::FourBars));
}
