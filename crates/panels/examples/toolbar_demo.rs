//! Opens the toolbar and hint bar with a simulated transport.

use std::time::Instant;

use gpui::{
    Action, App, AppContext as _, Context, Entity, FocusHandle, InteractiveElement as _,
    IntoElement, KeyBinding, ParentElement as _, Render, Styled as _, TaskExt as _,
    TitlebarOptions, Window, div,
};
use studio_core::{
    Bpm, Edit, EngineCommand, EngineControl, EngineSendError, EngineState, PPQ, PanelKind, Pattern,
    PlayMode, SECONDS_PER_MINUTE, Snap, Tick,
};
use studio_panels::{HintBar, Toolbar};
use studio_state::{AppState, ProjectEvent, WorkspaceState, actions::*};
use studio_ui::theme;

struct Demo {
    focus: FocusHandle,
    toolbar: Entity<Toolbar>,
    hint: Entity<HintBar>,
}

impl Demo {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let project = AppState::global(cx).project.clone();
        cx.subscribe(&project, |_, project, event, cx| {
            if let ProjectEvent::Changed(scope) = event {
                tracing::info!(
                    ?scope,
                    history_len = project.read(cx).history_len(),
                    "project changed"
                );
            }
        })
        .detach();
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        Self {
            focus,
            toolbar: cx.new(|cx| Toolbar::new(window, cx)),
            hint: cx.new(|cx| HintBar::new(window, cx)),
        }
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("Workspace")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .bg(theme(cx).colors.background)
            .child(self.toolbar.clone())
            .child(div().flex_1())
            .child(self.hint.clone())
    }
}

fn configure_actions(cx: &mut App) {
    let workspace = Some("Workspace && !Input");
    cx.bind_keys([
        KeyBinding::new("space", TogglePlay, workspace),
        KeyBinding::new("l", ToggleSongMode, workspace),
        KeyBinding::new(
            studio_ui::primary_shortcut!("m"),
            ToggleMetronome,
            workspace,
        ),
        KeyBinding::new("=", NextPattern, workspace),
        KeyBinding::new("-", PrevPattern, workspace),
        KeyBinding::new("f5", TogglePlaylist, workspace),
        KeyBinding::new("f6", ToggleChannelRack, workspace),
        KeyBinding::new("f7", TogglePianoRoll, workspace),
        KeyBinding::new("f9", ToggleMixer, workspace),
        KeyBinding::new("alt-f8", ToggleBrowser, workspace),
    ]);
    cx.on_action(|action: &TogglePlay, cx| {
        log_action(action, cx);
        let engine = AppState::global(cx).engine.clone();
        engine.update(cx, |engine, _| {
            let command = if engine.state().playing {
                EngineCommand::Pause
            } else {
                EngineCommand::Play
            };
            engine.send(command);
        });
    })
    .on_action(|action: &ToggleSongMode, cx| {
        edit_workspace(action, cx, |state, cx| {
            let mode = match state.play_mode {
                PlayMode::Pattern => PlayMode::Song,
                PlayMode::Song => PlayMode::Pattern,
            };
            state.set_play_mode(mode, cx);
        })
    })
    .on_action(|action: &ToggleMetronome, cx| {
        edit_workspace(action, cx, |state, cx| {
            state.set_metronome(!state.metronome, cx)
        });
        let app = AppState::global(cx);
        let engine = app.engine.clone();
        let enabled = app.workspace.read(cx).metronome;
        engine.update(cx, |engine, _| {
            engine.send(EngineCommand::SetMetronome(enabled))
        });
    })
    .on_action(|action: &NextPattern, cx| edit_workspace(action, cx, WorkspaceState::next_pattern))
    .on_action(|action: &PrevPattern, cx| edit_workspace(action, cx, WorkspaceState::prev_pattern))
    .on_action(|action: &ToggleSnap, cx| {
        edit_workspace(action, cx, |state, cx| {
            let snap = if state.snap == Snap::None {
                Snap::Line
            } else {
                Snap::None
            };
            state.set_snap(snap, cx);
        })
    })
    .on_action(|action: &ToggleTypingPiano, cx| {
        edit_workspace(action, cx, |state, cx| {
            state.set_typing_piano(!state.typing_piano, cx);
        })
    })
    .on_action(|action: &CloseAllPanels, cx| {
        edit_workspace(action, cx, |state, cx| {
            for panel in studio_core::DEFAULT_PANELS {
                state.set_panel_visible(panel.kind, false, cx);
            }
        })
    })
    .on_action(|action: &TogglePlaylist, cx| toggle_panel(action, PanelKind::Playlist, cx))
    .on_action(|action: &TogglePianoRoll, cx| toggle_panel(action, PanelKind::PianoRoll, cx))
    .on_action(|action: &ToggleChannelRack, cx| toggle_panel(action, PanelKind::ChannelRack, cx))
    .on_action(|action: &ToggleMixer, cx| toggle_panel(action, PanelKind::Mixer, cx))
    .on_action(|action: &ToggleBrowser, cx| toggle_panel(action, PanelKind::Browser, cx))
    .on_action(|action: &Undo, cx| {
        log_action(action, cx);
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| project.undo_toggle(cx));
    })
    .on_action(|action: &UndoStep, cx| {
        log_action(action, cx);
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| project.undo(cx));
    })
    .on_action(|action: &Redo, cx| {
        log_action(action, cx);
        let project = AppState::global(cx).project.clone();
        project.update(cx, |project, cx| project.redo(cx));
    })
    .on_action(log_action::<Open>)
    .on_action(log_action::<Save>)
    .on_action(log_action::<SaveAs>)
    .on_action(log_action::<SaveNewVersion>)
    .on_action(log_action::<ExportWav>)
    .on_action(log_action::<NextEmptyPattern>)
    .on_action(log_action::<ClonePattern>)
    .on_action(log_action::<RenamePattern>)
    .on_action(log_action::<OpenHelp>);
}

fn log_action<A: Action>(action: &A, _: &mut App) {
    tracing::info!(action = action.name(), "toolbar action");
}

fn edit_workspace(
    action: &impl Action,
    cx: &mut App,
    edit: impl FnOnce(&mut WorkspaceState, &mut Context<WorkspaceState>),
) {
    log_action(action, cx);
    let workspace = AppState::global(cx).workspace.clone();
    workspace.update(cx, edit);
}

fn toggle_panel(action: &impl Action, panel: PanelKind, cx: &mut App) {
    edit_workspace(action, cx, |state, cx| {
        state.set_panel_visible(panel, !state.panels.is_visible(panel), cx);
    });
}

struct DemoEngine {
    state: EngineState,
    tempo: Bpm,
    position: f64,
    last_update: Instant,
}

impl EngineControl for DemoEngine {
    fn send(&mut self, command: EngineCommand) -> Result<(), EngineSendError> {
        self.latest_state();
        match command {
            EngineCommand::Play => self.state.playing = true,
            EngineCommand::Pause => self.state.playing = false,
            EngineCommand::Stop => {
                self.state.playing = false;
                self.position = 0.0;
            }
            EngineCommand::SetPlayMode(mode) => {
                self.state.mode = mode;
                self.position = 0.0;
            }
            EngineCommand::SetTempo(tempo) => self.tempo = tempo,
            EngineCommand::SwapSong(song) => self.tempo = song.tempo,
            _ => {}
        }
        Ok(())
    }

    fn latest_state(&mut self) -> &EngineState {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_update).as_secs_f64();
        self.last_update = now;
        if self.state.playing {
            self.position += elapsed * self.tempo.0 * f64::from(PPQ) / SECONDS_PER_MINUTE;
        }
        self.state.playhead = Tick(self.position as u64);
        self.state.cpu_load = if self.state.playing { 0.14 } else { 0.0 };
        &self.state
    }

    fn collect_garbage(&mut self) -> usize {
        0
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .init();
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(|cx| {
            gpui::init(cx);
            studio_ui::init(cx);
            AppState::init(
                cx,
                Some(Box::new(DemoEngine {
                    state: EngineState::default(),
                    tempo: Bpm::default(),
                    position: 0.0,
                    last_update: Instant::now(),
                })),
            );
            let project = AppState::global(cx).project.clone();
            project.update(cx, |project, cx| {
                for index in 1..4 {
                    let pattern = Pattern::numbered(project.allocate_pattern_id(), index + 1);
                    if let Err(error) = project.apply(Edit::AddPattern { pattern, index }, cx) {
                        tracing::warn!(%error, "could not add demo pattern");
                    }
                }
            });
            configure_actions(cx);
            let options = gpui::WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some("Toolbar demo".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui::open_window(options, cx, |window, cx| cx.new(|cx| Demo::new(window, cx)))
                .detach_and_log_err(cx);
            cx.activate(true);
        });
}
