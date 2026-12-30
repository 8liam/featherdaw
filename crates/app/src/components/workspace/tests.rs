//! Drives the real window with the real key bindings against a recording engine.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::base::Root;
use gpui::component::WindowExt as _;
use gpui::{
    App, AppContext as _, Entity, Focusable as _, Modifiers, MouseButton, TestAppContext,
    VisualTestContext, point, px,
};
use studio_core::audio::{LaunchTarget, RecordingPosition};
use studio_core::{
    DEFAULT_PANELS, Edit, EngineCommand, EngineControl, EngineSendError, EngineState,
    LaunchContent, LaunchMode, LaunchQuantize, LaunchSlot, PanelGeometry, PanelKind, PlayMode,
    Snap, ThemeChoice, Tick,
};
use studio_project::AppSettings;
use studio_state::{AppState, EditTool, SettingsTab};

use super::config::{STAR_PROMPT_DELAY, STAR_PROMPT_RETRY};
use super::types::{Launch, PanelId, Workspace};
use crate::audio::midi::{Event, Message};
use crate::keymap;
use crate::utils::LaunchOptions;

mod controls;
mod devices;
mod frame_bench;
mod mpe;
mod panels;
mod plugins;
mod samples;
mod scenario;
mod to_midi;
mod window_shot;

type Commands = Rc<RefCell<Vec<EngineCommand>>>;

/// Distance from a panel's right edge to its title text, past the three
/// 16 px window buttons, their gaps and the bar padding.
const TITLE_GRAB_FROM_RIGHT: f32 = 75.0;

struct Recorder {
    commands: Commands,
    state: EngineState,
}

impl EngineControl for Recorder {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError> {
        match &command {
            EngineCommand::Play => self.state.playing = true,
            EngineCommand::Stop | EngineCommand::Pause => self.state.playing = false,
            EngineCommand::StartRecording { .. } => {
                self.state.recording = Some(RecordingPosition {
                    origin: Tick(0),
                    elapsed: Tick(0),
                    started_at: Some(Instant::now()),
                });
            }
            _ => {}
        }
        self.commands.borrow_mut().push(command);
        Ok(())
    }

    fn latest_state(&mut self) -> &EngineState {
        &self.state
    }

    fn collect_garbage(&mut self) -> usize {
        0
    }
}

struct Harness<'a> {
    workspace: Entity<Workspace>,
    commands: Commands,
    cx: &'a mut VisualTestContext,
}

impl Harness<'_> {
    /// Lets the engine bridge poll and the window settle.
    fn settle(&mut self) {
        self.cx.executor().advance_clock(Duration::from_millis(100));
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.settle();
    }

    fn visible(&mut self, kind: PanelKind) -> bool {
        self.cx.update(|_, cx| {
            AppState::global(cx)
                .workspace
                .read(cx)
                .panels
                .is_visible(kind)
        })
    }

    fn focused(&mut self) -> Option<PanelKind> {
        let workspace = self.workspace.clone();
        let id = self
            .cx
            .update(|window, cx| workspace.update(cx, |this, cx| this.focused_panel(window, cx)));
        match id? {
            PanelId::Fixed(kind) => Some(kind),
            PanelId::Plugin(_) => None,
        }
    }

    fn sent_note_ons(&self) -> usize {
        self.commands
            .borrow()
            .iter()
            .filter(|command| matches!(command, EngineCommand::NoteOn { .. }))
            .count()
    }

    fn sent(&self, wanted: &EngineCommand) -> usize {
        self.commands
            .borrow()
            .iter()
            .filter(|command| *command == wanted)
            .count()
    }

    fn history_len(&mut self) -> usize {
        self.cx
            .update(|_, cx| AppState::global(cx).project.read(cx).history_len())
    }

    fn geometry(&mut self, kind: PanelKind) -> PanelGeometry {
        let workspace = self.workspace.clone();
        self.cx.update(|_, cx| {
            workspace
                .read(cx)
                .floating(kind)
                .map(|panel| panel.frame.read(cx).geometry())
                .unwrap()
        })
    }
}

fn launch(cx: &mut TestAppContext) -> Harness<'_> {
    let commands = Commands::default();
    let engine = Recorder {
        commands: commands.clone(),
        state: EngineState::default(),
    };
    let (workspace, cx) = launch_window(cx, Box::new(engine));
    Harness {
        workspace,
        commands,
        cx,
    }
}

fn launch_window(
    cx: &mut TestAppContext,
    engine: Box<dyn EngineControl>,
) -> (Entity<Workspace>, &mut VisualTestContext) {
    let midi = Rc::new(crate::audio::midi::Midir);
    launch_on(cx, midi, |cx| AppState::init(cx, Some(engine)))
}

/// Opens the main window on the stores `init` makes.
fn launch_on(
    cx: &mut TestAppContext,
    midi: Rc<dyn crate::audio::midi::Backend>,
    init: impl FnOnce(&mut App),
) -> (Entity<Workspace>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui::init(cx);
        studio_ui::init(cx);
        studio_utils::paths::isolate_config_dir();
        init(cx);
        cx.bind_keys(keymap::key_bindings());
    });
    let built = Rc::new(RefCell::new(None));
    let slot = built.clone();
    let window = cx.add_window(move |window, cx| {
        let launch = Launch {
            options: LaunchOptions::default(),
            started: Instant::now(),
            settings: AppSettings::default(),
            audio_error: None,
            midi,
            autosave: None,
        };
        let workspace = cx.new(|cx| Workspace::new(launch, window, cx));
        *slot.borrow_mut() = Some(workspace.clone());
        // The app mounts the same host, and it decides which views redraw.
        let host = studio_ui::TooltipHost::mount(workspace, window, cx);
        Root::new(host, window, cx)
    });
    let workspace = built.borrow_mut().take().unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1440.0), px(900.0)));
    cx.run_until_parked();
    (workspace, cx)
}

#[gpui::test]
fn audio_and_midi_settings_open_from_f10(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("f10");
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui::test]
fn the_command_palette_runs_the_best_match_and_escape_closes_it(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let dialog = |app: &mut Harness| app.cx.update(|window, cx| window.has_active_dialog(cx));
    app.keys("secondary-shift-p");
    assert!(dialog(&mut app));
    app.cx.simulate_input("metro");
    app.settle();
    app.keys("enter");
    assert!(!dialog(&mut app));
    assert_eq!(app.sent(&EngineCommand::SetMetronome(true)), 1);
    // Panel commands reach the panel that had the focus.
    app.keys("f9");
    app.keys("secondary-shift-p");
    app.cx.simulate_input("close the focused");
    app.settle();
    app.keys("enter");
    assert!(!app.visible(PanelKind::Mixer));
    // Editor commands reach the focused editor.
    let playlist = app.workspace.clone();
    app.cx.update(|window, cx| {
        let focus = playlist.read(cx).playlist.focus_handle(cx);
        window.focus(&focus, cx);
    });
    app.keys("secondary-shift-p");
    app.cx.simulate_input("playlist select delete tool");
    app.settle();
    app.keys("enter");
    let tool = app
        .cx
        .update(|_, cx| AppState::global(cx).workspace.read(cx).tool);
    assert_eq!(tool, EditTool::Delete);
    app.keys("secondary-shift-p");
    app.cx.simulate_input("xyz");
    app.keys("escape");
    assert!(!dialog(&mut app));
}

#[gpui::test]
fn question_mark_opens_the_shortcuts_sheet(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("shift-/");
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui::test]
fn quitting_with_unsaved_changes_replaces_the_shortcuts_sheet_with_the_question(
    cx: &mut TestAppContext,
) {
    let mut app = launch(cx);
    app.keys("secondary-shift-c");
    app.keys("f1");
    let workspace = app.workspace.clone();
    let sheet_open = |app: &mut Harness| {
        app.cx
            .update(|_, cx| workspace.read(cx).transient.is_some())
    };
    assert!(sheet_open(&mut app));
    app.keys("secondary-q");
    assert!(!sheet_open(&mut app));
    // The unsaved changes question took its place: Return saves, which asks
    // for a file because the project has none.
    app.keys("enter");
    assert!(app.cx.did_prompt_for_new_path());
    app.cx.simulate_new_path_selection(|_| None);
    app.settle();
}

#[gpui::test]
fn the_star_prompt_waits_for_dialogs_then_opens_the_repository(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let notices = |app: &mut Harness| app.cx.update(|window, cx| window.notifications(cx).len());
    let wait = |app: &mut Harness, time: Duration| {
        app.cx.executor().advance_clock(time);
        app.settle();
    };
    app.keys("f1");
    wait(&mut app, STAR_PROMPT_DELAY);
    assert_eq!(notices(&mut app), 0);
    app.keys("escape");
    wait(&mut app, STAR_PROMPT_RETRY);
    assert_eq!(notices(&mut app), 1);
    // Let the slide-in finish, then click.
    wait(&mut app, Duration::from_secs(1));
    let button = app.cx.debug_bounds("star-open").unwrap();
    app.cx.simulate_click(button.center(), Modifiers::default());
    wait(&mut app, Duration::from_secs(1));
    assert_eq!(
        app.cx.opened_url().as_deref(),
        Some(studio_host_common::config::HOST_URL)
    );
    assert_eq!(notices(&mut app), 0);
    wait(&mut app, STAR_PROMPT_DELAY);
    assert_eq!(notices(&mut app), 0);
}

#[gpui::test]
fn the_appearance_tab_switches_the_theme_at_once(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let choice = |app: &mut Harness| app.cx.update(|_, cx| studio_ui::theme_status(cx).choice);
    app.cx.dispatch_action(studio_state::actions::OpenSettings {
        tab: SettingsTab::Appearance,
    });
    app.settle();
    // Let the dialog slide in, then open the list.
    app.cx.executor().advance_clock(Duration::from_secs(1));
    app.settle();
    let field = app.cx.debug_bounds("settings-theme").unwrap();
    app.cx.simulate_click(field.center(), Modifiers::default());
    app.settle();
    // The first key opens the list, the second moves to Light.
    app.keys("down");
    app.keys("down");
    app.keys("enter");
    assert_eq!(choice(&mut app), ThemeChoice::Light);
    // Cancel keeps it.
    app.keys("escape");
    assert!(!app.cx.update(|window, cx| window.has_active_dialog(cx)));
    assert_eq!(choice(&mut app), ThemeChoice::Light);
}

#[gpui::test]
fn a_new_window_shows_the_default_panels(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    for default in DEFAULT_PANELS {
        assert_eq!(
            app.visible(default.kind),
            default.visible,
            "{:?}",
            default.kind
        );
    }
    assert_eq!(app.focused(), Some(PanelKind::ChannelRack));
}

#[gpui::test]
fn space_plays_and_stops_and_l_switches_to_song_mode(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("space");
    assert_eq!(app.sent(&EngineCommand::Play), 1);
    app.keys("space");
    assert_eq!(app.sent(&EngineCommand::Stop), 1);
    app.keys("secondary-space");
    app.keys("secondary-space");
    assert_eq!(app.sent(&EngineCommand::Pause), 1);
    app.keys("l");
    assert_eq!(app.sent(&EngineCommand::SetPlayMode(PlayMode::Song)), 1);
    app.keys("secondary-m");
    app.keys(keymap::PANIC);
    assert_eq!(app.sent(&EngineCommand::SetMetronome(true)), 1);
    assert_eq!(app.sent(&EngineCommand::Panic), 1);
}

#[gpui::test]
fn opening_the_piano_roll_from_state_raises_and_focuses_it(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("f12");
    assert_eq!(app.focused(), Some(PanelKind::Playlist));
    let channel = app.cx.update(|_, cx| {
        let app = AppState::global(cx);
        let channel = app.project.read(cx).project().channels[1].id;
        app.workspace.clone().update(cx, |state, cx| {
            state.open_piano_roll(None, channel, cx);
        });
        channel
    });
    app.settle();
    assert!(app.visible(PanelKind::PianoRoll));
    assert_eq!(app.focused(), Some(PanelKind::PianoRoll));
    let selected = app.cx.update(|_, cx| {
        AppState::global(cx)
            .workspace
            .read(cx)
            .selected_channels
            .first()
            .copied()
    });
    assert_eq!(selected, Some(channel));
    // Showing an open panel keeps it open, unlike F7.
    app.cx.update(|_, cx| {
        AppState::global(cx)
            .workspace
            .clone()
            .update(cx, |state, cx| state.show_panel(PanelKind::PianoRoll, cx));
    });
    app.settle();
    assert!(app.visible(PanelKind::PianoRoll));
}

#[gpui::test]
fn f2_in_the_playlist_without_a_selection_still_renames_the_pattern(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("f5");
    assert_eq!(app.focused(), Some(PanelKind::Playlist));
    app.keys("f2");
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
}

#[gpui::test]
fn window_keys_open_focus_cycle_and_close_panels(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    for (key, kind) in [("f7", PanelKind::PianoRoll), ("f9", PanelKind::Mixer)] {
        app.keys(key);
        assert!(app.visible(kind));
        assert_eq!(app.focused(), Some(kind));
    }
    app.keys("escape");
    assert!(!app.visible(PanelKind::Mixer));
    assert_eq!(app.focused(), Some(PanelKind::PianoRoll));
    app.keys("tab");
    assert_ne!(app.focused(), Some(PanelKind::PianoRoll));
    app.keys("f12");
    assert!(!app.visible(PanelKind::ChannelRack) && !app.visible(PanelKind::PianoRoll));
    assert_eq!(app.focused(), Some(PanelKind::Playlist));
    app.keys("f6");
    assert_eq!(app.focused(), Some(PanelKind::ChannelRack));
    app.keys("enter");
    assert!(!app.visible(PanelKind::ChannelRack) && !app.visible(PanelKind::Browser));
    app.keys("enter");
    assert!(app.visible(PanelKind::ChannelRack) && app.visible(PanelKind::Browser));
    app.keys(studio_ui::bindings::BROWSER_KEY);
    assert!(!app.visible(PanelKind::Browser));
    // F5 brings the focus back to the playlist before it hides it.
    app.keys("tab");
    assert_eq!(app.focused(), Some(PanelKind::ChannelRack));
    app.keys("f5");
    assert!(app.visible(PanelKind::Playlist));
    assert_eq!(app.focused(), Some(PanelKind::Playlist));
    app.keys("f5");
    assert!(!app.visible(PanelKind::Playlist));
    app.keys("shift-f5");
    assert!(app.visible(PanelKind::Performance));
    assert_eq!(app.focused(), Some(PanelKind::Performance));
    app.keys("shift-f5");
    assert!(!app.visible(PanelKind::Performance));
}

#[gpui::test]
fn midi_keys_launch_their_slot_instead_of_playing_a_note(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let track = app.cx.update(|_, cx| {
        let store = AppState::global(cx).project.clone();
        store.update(cx, |store, cx| {
            let track = store.project().playlist.tracks[0].id;
            let slot = LaunchSlot {
                track,
                scene: 0,
                content: LaunchContent::Stop,
                mode: LaunchMode::Gate,
                key: Some(36),
            };
            for edit in [
                Edit::SetLaunchSlot {
                    track,
                    scene: 0,
                    slot: Some(slot),
                },
                Edit::SetPerformance {
                    enabled: true,
                    quantize: LaunchQuantize::Bar,
                },
            ] {
                store.apply(edit, cx).unwrap();
            }
            track
        })
    });
    app.settle();
    let workspace = app.workspace.clone();
    // The sustain pedal is down, which holds notes but not slots.
    let messages = [
        Message::Sustain(true),
        Message::NoteOn {
            key: 36,
            velocity: 1.0,
        },
        Message::NoteOff(36),
        Message::NoteOn {
            key: 37,
            velocity: 1.0,
        },
    ];
    app.commands.borrow_mut().clear();
    app.cx.update(|_, cx| {
        workspace.update(cx, |this, cx| {
            for message in messages {
                let event = Event {
                    port: 0,
                    channel: 0,
                    message,
                    received_at: Instant::now(),
                };
                this.midi_event(event, cx);
            }
        });
    });
    let commands = app.commands.borrow();
    let live: Vec<_> = commands
        .iter()
        .filter(|command| {
            matches!(
                command,
                EngineCommand::Launch { .. }
                    | EngineCommand::ReleaseLaunch { .. }
                    | EngineCommand::NoteOn { .. }
            )
        })
        .collect();
    let slot = LaunchTarget::Slot { track, scene: 0 };
    assert!(
        matches!(
            live[..],
            [
                EngineCommand::Launch { target, .. },
                EngineCommand::ReleaseLaunch { target: released },
                EngineCommand::NoteOn { key: 37, .. },
            ] if *target == slot && *released == slot
        ),
        "{live:?}"
    );
}

#[gpui::test]
fn typing_in_the_browser_search_triggers_no_shortcuts(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let workspace = app.workspace.clone();
    app.cx.update(|window, cx| {
        let focus = workspace.read(cx).browser.focus_handle(cx);
        window.focus(&focus, cx);
    });
    app.keys("secondary-f");
    let in_input = app.cx.update(|window, _| {
        window
            .context_stack()
            .iter()
            .any(|context| context.contains("Input"))
    });
    assert!(in_input, "the search shortcut focuses the search box");
    #[cfg(not(target_os = "macos"))]
    {
        app.keys("secondary-h");
        assert_eq!(app.sent(&EngineCommand::Panic), 0);
        app.keys("secondary-shift-h");
        assert_eq!(app.sent(&EngineCommand::Panic), 1);
    }
    let before = app
        .cx
        .update(|_, cx| AppState::global(cx).workspace.read(cx).tool);
    app.keys("p d c e l space backspace");
    let (tool, snap, mode) = app.cx.update(|_, cx| {
        let state = AppState::global(cx).workspace.read(cx);
        (state.tool, state.snap, state.play_mode)
    });
    assert_eq!(tool, before);
    assert_eq!(mode, PlayMode::Pattern);
    assert_ne!(snap, Snap::None);
    assert_eq!(app.sent(&EngineCommand::Play), 0);
    // The same keys select tools once the playlist has the focus.
    let playlist = app.workspace.clone();
    app.cx.update(|window, cx| {
        let focus = playlist.read(cx).playlist.focus_handle(cx);
        window.focus(&focus, cx);
    });
    app.keys("d");
    let tool = app
        .cx
        .update(|_, cx| AppState::global(cx).workspace.read(cx).tool);
    assert_eq!(tool, EditTool::Delete);
}

#[gpui::test]
fn typing_keyboard_plays_the_selected_channel_instead_of_shortcuts(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("secondary-t");
    app.cx.simulate_keystrokes("z");
    app.cx.simulate_keystrokes("l");
    app.settle();
    let notes: Vec<_> = app
        .commands
        .borrow()
        .iter()
        .filter_map(|command| match command {
            EngineCommand::NoteOn { channel, key, .. } => Some((*channel, *key)),
            _ => None,
        })
        .collect();
    assert_eq!(notes, [(0, 60)]);
    // L is not a piano key, so it still switches the play mode.
    assert_eq!(app.sent(&EngineCommand::SetPlayMode(PlayMode::Song)), 1);
    app.cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("z").unwrap(),
    });
    app.settle();
    assert_eq!(
        app.sent(&EngineCommand::NoteOff {
            channel: 0,
            key: 60
        }),
        1
    );
    app.keys("x secondary-t");
    assert_eq!(
        app.sent(&EngineCommand::NoteOff {
            channel: 0,
            key: 62
        }),
        1
    );
}

/// Activates the window, which focus events need, turns the typing
/// keyboard on and holds Z, which plays key 60.
fn hold_typed_note(app: &mut Harness<'_>) {
    app.cx.update(|window, _| window.activate_window());
    app.settle();
    assert!(app.cx.update(|window, _| window.is_window_active()));
    app.keys("secondary-t");
    app.cx.simulate_keystrokes("z");
    app.settle();
    assert_eq!(app.sent_note_ons(), 1);
}

const TYPED_OFF: EngineCommand = EngineCommand::NoteOff {
    channel: 0,
    key: 60,
};

#[gpui::test]
fn a_typed_note_ends_when_the_window_loses_focus(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    hold_typed_note(&mut app);
    app.cx.deactivate_window();
    app.settle();
    assert_eq!(app.sent(&TYPED_OFF), 1);
}

#[gpui::test]
fn a_typed_note_ends_when_command_goes_down(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    hold_typed_note(&mut app);
    app.cx.simulate_modifiers_change(gpui::Modifiers::command());
    app.settle();
    assert_eq!(app.sent(&TYPED_OFF), 1);
    // macOS then sends no key up for Z; a late one must not send a second off.
    app.cx.simulate_modifiers_change(gpui::Modifiers::none());
    app.cx.simulate_event(gpui::KeyUpEvent {
        keystroke: gpui::Keystroke::parse("z").unwrap(),
    });
    app.settle();
    assert_eq!(app.sent(&TYPED_OFF), 1);
}

#[gpui::test]
fn a_typed_note_ends_when_a_dialog_takes_focus(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    hold_typed_note(&mut app);
    app.keys("f10");
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
    assert_eq!(app.sent(&TYPED_OFF), 1);
}

#[gpui::test]
fn undo_toggles_steps_and_redoes(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let patterns = |app: &mut Harness<'_>| {
        app.cx.update(|_, cx| {
            AppState::global(cx)
                .project
                .read(cx)
                .project()
                .patterns
                .len()
        })
    };
    app.keys("secondary-shift-c secondary-shift-c");
    assert_eq!(patterns(&mut app), 3);
    app.keys("secondary-z");
    assert_eq!(patterns(&mut app), 2);
    app.keys("secondary-z");
    assert_eq!(patterns(&mut app), 3, "FL toggle redoes the last edit");
    app.keys("secondary-alt-z secondary-alt-z");
    assert_eq!(patterns(&mut app), 1);
    app.keys("secondary-shift-z");
    assert_eq!(patterns(&mut app), 2);
}

#[gpui::test]
fn pattern_keys_move_between_patterns_and_find_empty_ones(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let current = |app: &mut Harness<'_>| {
        app.cx.update(|_, cx| {
            let state = AppState::global(cx);
            let id = state.workspace.read(cx).current_pattern;
            state.project.read(cx).project().pattern_index(id)
        })
    };
    let snap = |app: &mut Harness<'_>| {
        app.cx
            .update(|_, cx| AppState::global(cx).workspace.read(cx).snap)
    };
    app.keys("backspace");
    assert_eq!(snap(&mut app), Snap::None);
    app.keys("backspace");
    assert_eq!(snap(&mut app), Snap::Line);
    app.keys("secondary-f4");
    assert_eq!(current(&mut app), Some(1));
    app.keys("-");
    assert_eq!(current(&mut app), Some(0));
    app.keys("=");
    assert_eq!(current(&mut app), Some(1));
    // Numpad minus and plus step too.
    app.keys("-");
    app.keys("+");
    assert_eq!(current(&mut app), Some(1));
    let color = |app: &mut Harness<'_>| {
        app.cx.update(|_, cx| {
            let state = AppState::global(cx);
            let id = state.workspace.read(cx).current_pattern;
            state
                .project
                .read(cx)
                .project()
                .pattern(id)
                .map(|p| p.color)
        })
    };
    let before = color(&mut app);
    // Rename through the dialog; F2 again cycles the color.
    app.keys("f2");
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
    app.keys("f2");
    let first = color(&mut app);
    assert_ne!(first, before);
    app.keys("f2");
    assert_ne!(color(&mut app), first);
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
    app.keys("secondary-a b e a t enter");
    let name = app.cx.update(|_, cx| {
        let state = AppState::global(cx);
        let id = state.workspace.read(cx).current_pattern;
        state
            .project
            .read(cx)
            .project()
            .pattern(id)
            .map(|pattern| pattern.name.clone())
    });
    assert_eq!(name.as_deref(), Some("beat"));
}

#[gpui::test]
fn pattern_list_keys_name_insert_delete_and_move(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let names = |app: &mut Harness<'_>| {
        app.cx.update(|_, cx| {
            let state = AppState::global(cx);
            let project = state.project.read(cx).project();
            let current = state.workspace.read(cx).current_pattern;
            let names: Vec<String> = project
                .patterns
                .iter()
                .map(|pattern| pattern.name.clone())
                .collect();
            (names, project.pattern_index(current))
        })
    };
    // F4 finds the next empty pattern and asks for its name.
    app.keys("f4");
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
    app.keys("secondary-a i n t r o enter");
    assert_eq!(
        names(&mut app),
        (vec!["Pattern 1".into(), "intro".into()], Some(1))
    );

    // Insert goes before the current pattern and takes a new number.
    app.keys("secondary-shift-insert");
    assert_eq!(
        names(&mut app),
        (
            vec!["Pattern 1".into(), "Pattern 3".into(), "intro".into()],
            Some(1)
        )
    );
    // Shift+F4 picks the first empty pattern from the top.
    app.keys("shift-f4");
    assert_eq!(names(&mut app).1, Some(0));
    app.keys("= =");
    assert_eq!(names(&mut app).1, Some(2));

    // Move keeps the selection on the moved pattern and stops at the ends.
    app.keys("secondary-shift-up");
    assert_eq!(
        names(&mut app),
        (
            vec!["Pattern 1".into(), "intro".into(), "Pattern 3".into()],
            Some(1)
        )
    );
    app.keys("secondary-shift-up secondary-shift-up");
    assert_eq!(names(&mut app).0[0], "intro");
    assert_eq!(names(&mut app).1, Some(0));
    app.keys("secondary-shift-down");
    assert_eq!(names(&mut app).1, Some(1));

    // Delete selects the pattern that takes the deleted one's place.
    app.keys("secondary-shift-delete");
    assert_eq!(
        names(&mut app),
        (vec!["Pattern 1".into(), "Pattern 3".into()], Some(1))
    );
    app.keys("secondary-shift-delete");
    assert_eq!(names(&mut app), (vec!["Pattern 1".into()], Some(0)));
    // The last pattern stays.
    app.keys("secondary-shift-delete");
    assert_eq!(names(&mut app), (vec!["Pattern 1".into()], Some(0)));
    app.keys("secondary-z");
    assert_eq!(names(&mut app).0.len(), 2, "delete is one undo step");
}

#[gpui::test]
fn the_whole_gap_beside_the_browser_resizes_it(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let gap = super::config::SPLIT_HALF_GAP * 2.0;
    let modifiers = Modifiers::default();
    for inset in [1.0, gap - 1.0] {
        let desk = app.cx.debug_bounds("desk").unwrap();
        let workspace = app.workspace.clone();
        let width = |app: &mut Harness| app.cx.update(|_, cx| workspace.read(cx).browser_width);
        let before = width(&mut app);
        assert_eq!(desk.left(), px(before + gap));
        let grab = point(px(before + inset), desk.center().y);
        app.cx
            .simulate_mouse_down(grab, MouseButton::Left, modifiers);
        for step in 1..=4 {
            let at = point(grab.x + px(step as f32 * 10.0), grab.y);
            app.cx.simulate_mouse_move(at, MouseButton::Left, modifiers);
        }
        let end = point(grab.x + px(40.0), grab.y);
        app.cx.simulate_mouse_up(end, MouseButton::Left, modifiers);
        app.settle();
        let after = width(&mut app);
        assert!((after - before - 40.0).abs() <= gap, "{before} to {after}");
        let desk = app.cx.debug_bounds("desk").unwrap();
        assert_eq!(desk.left(), px(after + gap));
    }
}

#[gpui::test]
fn dragging_a_panel_is_one_undo_step_and_undo_moves_it_back(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    let start = app.geometry(PanelKind::ChannelRack);
    let desk = app.cx.debug_bounds("desk").unwrap();
    // Header controls fill the left of the title bar; the title next to the
    // window buttons is the drag area.
    let grab = point(
        desk.origin.x + px(start.x + start.width - TITLE_GRAB_FROM_RIGHT),
        desk.origin.y + px(start.y + 12.0),
    );
    let modifiers = Modifiers::default();
    let history = app.history_len();
    app.cx
        .simulate_mouse_down(grab, MouseButton::Left, modifiers);
    for step in 1..=5 {
        let at = point(
            grab.x + px(step as f32 * 10.0),
            grab.y + px(step as f32 * 6.0),
        );
        app.cx.simulate_mouse_move(at, MouseButton::Left, modifiers);
    }
    let end = point(grab.x + px(50.0), grab.y + px(30.0));
    app.cx.simulate_mouse_up(end, MouseButton::Left, modifiers);
    app.settle();
    let moved = app.geometry(PanelKind::ChannelRack);
    assert_eq!((moved.x, moved.y), (start.x + 50.0, start.y + 30.0));
    assert_eq!(app.history_len(), history + 1);
    let saved = app.cx.update(|_, cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .panels
            .clone()
    });
    assert!(saved.panels.contains(&moved));
    app.keys("secondary-alt-z");
    assert_eq!(app.geometry(PanelKind::ChannelRack), start);
}

#[gpui::test]
fn opening_a_path_asks_about_unsaved_changes_first(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let first = dir.path().join("first.osp");
    let second = dir.path().join("second.osp");
    let mut app = launch(cx);
    app.cx.executor().allow_parking();
    // The action goes to the active window, as it does after a click.
    app.cx.update(|window, _| window.activate_window());
    let workspace = app.workspace.clone();
    let write = |app: &mut Harness, path: &std::path::Path| {
        let path = path.to_path_buf();
        app.cx.update(|window, cx| {
            workspace.update(cx, |this, cx| this.write(path, None, window, cx));
        });
        app.settle();
    };
    // Requested from inside the window, as a panel's click handler would.
    let request = |app: &mut Harness, path: &std::path::Path| {
        let path = path.to_path_buf();
        app.cx
            .update(|_, cx| studio_state::actions::request_open(path, cx));
        app.settle();
    };
    let opened = |app: &mut Harness| {
        app.cx.update(|_, cx| {
            let store = AppState::global(cx).project.read(cx);
            (
                store.path().map(std::path::Path::to_path_buf),
                store.project().patterns.len(),
            )
        })
    };
    write(&mut app, &first);
    let (_, patterns) = opened(&mut app);

    // Dirty: the unsaved changes question comes first and Escape keeps the
    // project.
    app.keys("secondary-shift-c");
    request(&mut app, &first);
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
    app.keys("escape");
    assert_eq!(opened(&mut app), (Some(first.clone()), patterns + 1));

    // Clean: the file opens at once.
    write(&mut app, &second);
    request(&mut app, &first);
    assert!(!app.cx.update(|window, cx| window.has_active_dialog(cx)));
    assert_eq!(opened(&mut app), (Some(first), patterns));
}

#[gpui::test]
fn save_and_open_restore_panels_and_unsaved_changes_ask_first(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("demo.osp");
    let mut app = launch(cx);
    app.cx.executor().allow_parking();
    app.keys("f9");
    let workspace = app.workspace.clone();
    let target = path.clone();
    app.cx.update(|window, cx| {
        workspace.update(cx, |this, cx| this.write(target, None, window, cx));
    });
    app.settle();
    assert!(path.is_file());
    assert!(
        !app.cx
            .update(|_, cx| AppState::global(cx).project.read(cx).is_dirty())
    );

    app.keys("f9 f7 secondary-shift-c");
    assert!(!app.visible(PanelKind::Mixer));
    // Dirty: opening asks, and Cancel keeps the project.
    app.keys("secondary-o");
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
    app.keys("escape");
    assert!(!app.cx.update(|window, cx| window.has_active_dialog(cx)));
    // Quitting asks too.
    app.keys("secondary-q");
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
    app.keys("escape");
    // Return takes the default answer, Save, and then asks for the file.
    app.keys("secondary-o");
    app.keys("enter");
    assert!(
        !app.cx
            .update(|_, cx| AppState::global(cx).project.read(cx).is_dirty())
    );
    assert!(app.cx.did_prompt_for_paths());
    app.cx.simulate_path_prompt_response(|_| None);
    app.settle();

    app.keys("f9 f7");
    assert!(app.visible(PanelKind::Mixer));
    let workspace = app.workspace.clone();
    app.cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.open_then(path.clone(), false, None, window, cx);
        });
    });
    app.settle();
    assert!(!app.visible(PanelKind::Mixer), "saved visibility returns");
    assert!(app.visible(PanelKind::PianoRoll));
    let patterns = app.cx.update(|_, cx| {
        AppState::global(cx)
            .project
            .read(cx)
            .project()
            .patterns
            .len()
    });
    // Return saved the clone before the file dialog opened.
    assert_eq!(patterns, 2);
    // Cmd+N writes a numbered copy and continues in it.
    app.keys("secondary-n");
    assert!(dir.path().join("demo_2.osp").is_file());
}

#[gpui::test]
fn export_writes_a_wav_with_the_current_plugin_blob(cx: &mut TestAppContext) {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU8, Ordering};
    use studio_core::{Clip, ClipSource, Edit, EffectSlot, MixerTrackIndex, Tick};
    use studio_plugin::{
        Controller, ParamDescriptor, ParamId, PluginError, ProcessBlock, ProcessSetup, Processor,
        ProcessorConfig, ProcessorFactory, ProcessorId, ProcessorInfo, ProcessorInstance,
        ProcessorKind, ProcessorState, Registry, StateBlob,
    };

    struct Preset(Arc<AtomicU8>);
    impl Controller for Preset {
        fn params(&self) -> &[ParamDescriptor] {
            &[]
        }

        fn save_blob(&mut self) -> Option<StateBlob> {
            Some(StateBlob(vec![self.0.load(Ordering::Relaxed)]))
        }
    }

    struct Effect(u8);
    impl Processor for Effect {
        fn prepare(&mut self, _: &ProcessSetup) {}
        fn reset(&mut self) {}
        fn set_param(&mut self, _: ParamId, _: f64) {}

        fn process(&mut self, block: &mut ProcessBlock<'_>) {
            for output in &mut block.outputs {
                output.fill(f32::from(self.0) / 4.0);
            }
        }
    }

    struct Factory(ProcessorInfo, Arc<AtomicU8>);
    impl ProcessorFactory for Factory {
        fn info(&self) -> &ProcessorInfo {
            &self.0
        }

        fn create(&self, state: &ProcessorState) -> Result<ProcessorInstance, PluginError> {
            Ok(ProcessorInstance {
                processor: Box::new(Effect(state.blob.0.first().copied().unwrap_or(0))),
                controller: Box::new(Preset(self.1.clone())),
            })
        }
    }

    let id = ProcessorId::new("test.preset");
    let preset = Arc::new(AtomicU8::new(0));
    let mut registry = Registry::new();
    registry
        .register(Arc::new(Factory(
            ProcessorInfo {
                id: id.clone(),
                name: "Preset".into(),
                vendor: "Test".into(),
                kind: ProcessorKind::Effect,
            },
            preset.clone(),
        )))
        .unwrap();

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("song.wav");
    let mut app = launch(cx);
    app.cx.executor().allow_parking();
    app.cx.update(|_, cx| {
        let engine = AppState::global(cx).engine.clone();
        let project = AppState::global(cx).project.clone();
        engine.update(cx, |engine, cx| engine.set_registry(Arc::new(registry), cx));
        project.update(cx, |store, cx| {
            let slot = EffectSlot::new(store.allocate_effect_slot_id(), ProcessorConfig::new(id));
            store
                .apply(
                    Edit::AddEffect {
                        track: MixerTrackIndex(0),
                        slot,
                        index: 0,
                    },
                    cx,
                )
                .unwrap();
            let clip = Clip {
                id: store.allocate_clip_id(),
                track: store.project().playlist.tracks[0].id,
                start: Tick::ZERO,
                length: Tick(384),
                muted: false,
                source: ClipSource::Pattern {
                    pattern: store.project().patterns[0].id,
                    offset: Tick::ZERO,
                },
            };
            store
                .apply(Edit::AddClips { clips: vec![clip] }, cx)
                .unwrap();
        });
    });
    app.settle();
    preset.store(2, Ordering::Relaxed);
    let workspace = app.workspace.clone();
    let target = path.clone();
    app.cx.update(|window, cx| {
        workspace.update(cx, |this, cx| {
            this.export_to(target, Default::default(), window, cx);
        });
    });
    app.settle();
    let mut reader = hound::WavReader::open(&path).unwrap();
    assert_eq!(reader.spec().channels, 2);
    assert!((16_380..=16_385).contains(&reader.samples::<i16>().next().unwrap().unwrap()));
}

#[gpui::test]
fn f10_and_f11_open_the_settings_window(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    for key in ["f10", "f11"] {
        app.keys(key);
        assert!(
            app.cx.update(|window, cx| window.has_active_dialog(cx)),
            "{key}"
        );
        app.keys("escape");
        app.settle();
        assert!(!app.cx.update(|window, cx| window.has_active_dialog(cx)));
    }
}

#[gpui::test]
fn help_opens_and_every_menu_item_reaches_its_action(cx: &mut TestAppContext) {
    let mut app = launch(cx);
    app.keys("f1");
    assert!(app.cx.update(|window, cx| window.has_active_dialog(cx)));
    app.keys("escape");
    app.cx
        .dispatch_action(crate::menus::FromMenu(crate::menus::MenuCommand::Mixer));
    app.settle();
    assert!(app.visible(PanelKind::Mixer));
    app.cx.dispatch_action(crate::menus::ToggleDebugOverlay);
    app.settle();
    let workspace = app.workspace.clone();
    assert!(app.cx.update(|_, cx| workspace.read(cx).overlay.shown()));
    app.cx.dispatch_action(crate::menus::AddChannel);
    app.cx.dispatch_action(crate::menus::AddPlaylistTrack);
    app.settle();
    assert_eq!(app.history_len(), 2);
}
