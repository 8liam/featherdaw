//! Global actions: transport, history, modes and panel keys.

use gpui::component::WindowExt as _;
use gpui::{App, Context, Div, InteractiveElement as _, Window};
use studio_core::{Channel, Edit, EngineCommand, PanelKind, PlayMode, PlaylistTrack, Snap};

use studio_state::actions::*;
use studio_state::{AppState, WorkspaceState};
use studio_ui::control::{FocusNextControl, FocusPreviousControl, LeaveControl};

use super::config::{ADDED_CHANNEL_PREFIX, TYPING_OFF, TYPING_ON};
use super::patterns::{EmptySearch, PatternStep};
use super::types::{ExportFormat, Pending, SaveTarget, Workspace};
use crate::components::{command_palette, dialogs, plugins_dialog};
use crate::menus;

/// Binds each action type to a method call.
macro_rules! on_actions {
    ($element:ident, $cx:ident; $($action:ty => |$this:ident, $window:ident, $ctx:ident| $body:expr),+ $(,)?) => {
        $element$(.on_action($cx.listener(|$this, _: &$action, $window, $ctx| $body)))+
    };
}

fn update_workspace(
    cx: &mut App,
    change: impl FnOnce(&mut WorkspaceState, &mut Context<WorkspaceState>),
) {
    AppState::global(cx).workspace.clone().update(cx, change);
}

impl Workspace {
    pub(super) fn send(&self, command: EngineCommand, cx: &mut App) {
        AppState::global(cx)
            .engine
            .clone()
            .update(cx, |engine, cx| match command {
                EngineCommand::Play => engine.play(cx),
                command => engine.send(command),
            });
    }

    fn playing(cx: &App) -> bool {
        AppState::global(cx).engine.read(cx).state().playing
    }

    fn play_or_record(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if AppState::global(cx).workspace.read(cx).record_armed {
            self.begin_take(window, cx);
        } else {
            self.send(EngineCommand::Play, cx);
        }
    }

    fn stop(&mut self, pause: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_take(window, cx);
        self.send(
            if pause {
                EngineCommand::Pause
            } else {
                EngineCommand::Stop
            },
            cx,
        );
        // Also ends a clip or browser preview, as FL's Stop does.
        self.send(EngineCommand::StopPreview, cx);
    }

    fn toggle_play(&mut self, pause: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.take.is_some() || Self::playing(cx) {
            self.stop(pause, window, cx);
        } else {
            self.play_or_record(window, cx);
        }
    }

    /// Starts the transport as the command line asked.
    pub(super) fn start_playing(
        &mut self,
        play: bool,
        mode: Option<PlayMode>,
        cx: &mut Context<Self>,
    ) {
        if let Some(mode) = mode {
            update_workspace(cx, |state, cx| state.set_play_mode(mode, cx));
        }
        if play {
            self.send(EngineCommand::Play, cx);
        }
    }

    fn toggle_song_mode(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_take(window, cx);
        update_workspace(cx, |state, cx| {
            let mode = match state.play_mode {
                PlayMode::Pattern => PlayMode::Song,
                PlayMode::Song => PlayMode::Pattern,
            };
            state.set_play_mode(mode, cx);
        });
    }

    fn toggle_metronome(&mut self, cx: &mut Context<Self>) {
        let enabled = !AppState::global(cx).workspace.read(cx).metronome;
        update_workspace(cx, |state, cx| state.set_metronome(enabled, cx));
        self.send(EngineCommand::SetMetronome(enabled), cx);
    }

    fn panic(&mut self, cx: &mut Context<Self>) {
        self.release_all_live(cx);
        self.send(EngineCommand::Panic, cx);
    }

    fn toggle_typing_piano(&mut self, cx: &mut Context<Self>) {
        self.release_notes(cx);
        update_workspace(cx, |state, cx| {
            let on = !state.typing_piano;
            state.set_typing_piano(on, cx);
            state.set_hint(if on { TYPING_ON } else { TYPING_OFF }, cx);
        });
    }

    fn toggle_snap(&mut self, cx: &mut Context<Self>) {
        update_workspace(cx, |state, cx| {
            let snap = if state.snap == Snap::None {
                Snap::Line
            } else {
                Snap::None
            };
            state.set_snap(snap, cx);
        });
    }

    fn add_channel(&mut self, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let index = store.project().channels.len();
            let id = store.allocate_channel_id();
            let channel = Channel::sampler(id, format!("{ADDED_CHANNEL_PREFIX} {}", index + 1));
            if let Err(error) = store.apply(Edit::AddChannel { channel, index }, cx) {
                tracing::warn!(%error, "could not add a channel");
            }
        });
    }

    fn add_track(&mut self, cx: &mut Context<Self>) {
        let project = AppState::global(cx).project.clone();
        project.update(cx, |store, cx| {
            let index = store.project().playlist.tracks.len();
            let track = PlaylistTrack::numbered(store.allocate_playlist_track_id(), index + 1);
            if let Err(error) = store.apply(Edit::AddPlaylistTrack { track, index }, cx) {
                tracing::warn!(%error, "could not add a track");
            }
        });
    }

    fn toggle_overlay(&mut self, cx: &mut Context<Self>) {
        let shown = !self.overlay.shown();
        self.overlay.set_shown(shown, cx);
        cx.notify();
    }

    fn open_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if window.has_active_dialog(cx) {
            return;
        }
        let target = window
            .focused(cx)
            .unwrap_or_else(|| self.focus_handle.clone());
        self.transient = Some(command_palette::open(target, window, cx));
    }

    fn history(
        &mut self,
        step: fn(&mut studio_state::ProjectStore, &mut Context<studio_state::ProjectStore>),
        cx: &mut Context<Self>,
    ) {
        AppState::global(cx).project.clone().update(cx, step);
    }

    fn listen_transport(&self, element: Div, cx: &mut Context<Self>) -> Div {
        on_actions!(element, cx;
            TogglePlay => |this, window, cx| this.toggle_play(false, window, cx),
            PlayPause => |this, window, cx| this.toggle_play(true, window, cx),
            StopPlayback => |this, window, cx| this.stop(false, window, cx),
            ToggleRecord => |this, window, cx| this.toggle_record(window, cx),
            ToggleCountIn => |_this, _window, cx| update_workspace(cx, |state, cx| {
                state.count_in = !state.count_in;
                cx.notify();
            }),
            ToggleSongMode => |this, window, cx| this.toggle_song_mode(window, cx),
            ToggleMetronome => |this, _window, cx| this.toggle_metronome(cx),
            Panic => |this, _window, cx| this.panic(cx),
            ToggleTypingPiano => |this, _window, cx| this.toggle_typing_piano(cx),
            ToggleSnap => |this, _window, cx| this.toggle_snap(cx),
            Undo => |this, _window, cx| this.history(studio_state::ProjectStore::undo_toggle, cx),
            UndoStep => |this, _window, cx| this.history(studio_state::ProjectStore::undo, cx),
            Redo => |this, _window, cx| this.history(studio_state::ProjectStore::redo, cx),
            NextPattern => |_this, _window, cx| update_workspace(cx, WorkspaceState::next_pattern),
            PrevPattern => |_this, _window, cx| update_workspace(cx, WorkspaceState::prev_pattern),
            NextEmptyPattern => |this, _window, cx| this.empty_pattern(EmptySearch::AfterCurrent, cx),
            ClonePattern => |this, _window, cx| this.clone_pattern(cx),
            RenamePattern => |this, window, cx| this.rename_pattern(window, cx),
            NextEmptyPatternNamed => |this, window, cx| this.next_empty_pattern_named(window, cx),
            FirstEmptyPattern => |this, _window, cx| this.empty_pattern(EmptySearch::FromStart, cx),
            InsertPattern => |this, _window, cx| this.insert_pattern(cx),
            DeletePattern => |this, _window, cx| this.delete_pattern(cx),
            MovePatternUp => |this, _window, cx| this.move_pattern(PatternStep::Up, cx),
            MovePatternDown => |this, _window, cx| this.move_pattern(PatternStep::Down, cx),
            menus::AddChannel => |this, _window, cx| this.add_channel(cx),
            menus::AddPlaylistTrack => |this, _window, cx| this.add_track(cx),
            menus::RestartAudio => |this, window, cx| this.restart_audio(window, cx),
            menus::Hide => |_this, _window, cx| cx.hide(),
            menus::Minimize => |_this, window, _cx| window.minimize_window(),
        )
        .on_action(cx.listener(|this, action: &OpenSettings, window, cx| {
            this.open_settings(action.tab, window, cx);
        }))
    }

    fn listen_windows(&self, element: Div, cx: &mut Context<Self>) -> Div {
        on_actions!(element, cx;
            TogglePlaylist => |this, window, cx| this.toggle_panel(PanelKind::Playlist, window, cx),
            ToggleChannelRack => |this, window, cx| this.toggle_panel(PanelKind::ChannelRack, window, cx),
            TogglePianoRoll => |this, window, cx| this.toggle_panel(PanelKind::PianoRoll, window, cx),
            ToggleMixer => |this, window, cx| this.toggle_panel(PanelKind::Mixer, window, cx),
            ToggleBrowser => |this, window, cx| this.toggle_panel(PanelKind::Browser, window, cx),
            TogglePerformance =>
                |this, window, cx| this.toggle_panel(PanelKind::Performance, window, cx),
            MaximizePlaylist => |this, window, cx| this.maximize_playlist(window, cx),
            CloseFocusedPanel => |this, window, cx| this.close_focused(window, cx),
            CloseAllPanels => |this, window, cx| this.close_all(window, cx),
            FocusNextControl => |this, window, cx| this.step_control(Window::focus_next, window, cx),
            FocusPreviousControl =>
                |this, window, cx| this.step_control(Window::focus_prev, window, cx),
            LeaveControl => |this, window, cx| this.leave_control(window, cx),
            CyclePanels => |this, window, cx| this.cycle_panels(window, cx),
            studio_panels::channel_rack::actions::FocusPlaylist =>
                |this, window, cx| this.set_panel(PanelKind::Playlist, true, window, cx),
            menus::ToggleDebugOverlay => |this, _window, cx| this.toggle_overlay(cx),
            OpenHelp => |this, window, cx| this.transient = Some(dialogs::help(window, cx)),
            menus::ShowPlugins => |_this, window, cx| plugins_dialog::open(window, cx),
            menus::ShowPluginPicker => |_this, window, cx| studio_panels::plugin_picker::open(window, cx),
            menus::OpenCommandPalette => |this, window, cx| this.open_palette(window, cx),
        )
    }

    fn listen_files(&self, element: Div, cx: &mut Context<Self>) -> Div {
        on_actions!(element, cx;
            Open => |this, window, cx| this.request(Pending::OpenPicked, window, cx),
            OpenPackage => |this, window, cx| this.request(Pending::OpenPackagePicked, window, cx),
            NewFromUserTemplate =>
                |this, window, cx| this.request(Pending::NewFromUserTemplate, window, cx),
            SaveAsTemplate => |this, window, cx| this.save_as_template(window, cx),
            ExportPackage => |this, window, cx| this.export_package(window, cx),
            OpenDemo => |this, window, cx| this.open_demo(window, cx),
            Save => |this, window, cx| this.save(SaveTarget::Current, None, window, cx),
            SaveAs => |this, window, cx| this.save(SaveTarget::Pick, None, window, cx),
            SaveNewVersion => |this, window, cx| this.save(SaveTarget::NewVersion, None, window, cx),
            ExportWav => |this, window, cx| this.export(ExportFormat::Wav16, window, cx),
            menus::ExportWav24 => |this, window, cx| this.export(ExportFormat::Wav24, window, cx),
            ExportMidi => |this, window, cx| this.export_midi(window, cx),
            ImportMidi => |this, window, cx| this.import_midi(false, window, cx),
            ImportMidiPianoRoll => |this, window, cx| this.import_midi(true, window, cx),
            DumpScoreLog => |this, window, cx| this.dump_score_log(window, cx),
            LinkLastTweaked => |_this, window, cx| studio_panels::link_dialog::open_last_tweaked(window, cx),
            ControllerLinks => |_this, window, cx| studio_panels::link_dialog::open_links(window, cx),
            menus::ClearRecent => |this, window, cx| this.clear_recent(window, cx),
        )
    }

    /// Attaches every global action handler to the root element.
    pub(super) fn listen(&self, element: Div, cx: &mut Context<Self>) -> Div {
        let element = self.listen_transport(element, cx);
        let element = self.listen_windows(element, cx);
        self.listen_files(element, cx)
            .on_action(cx.listener(|this, action: &NewFromTemplate, window, cx| {
                this.request(Pending::NewFromTemplate(action.template), window, cx);
            }))
            .on_action(cx.listener(|this, action: &OpenRecent, window, cx| {
                this.open_recent(action.index, window, cx);
            }))
            .on_action(cx.listener(|this, action: &OpenPath, window, cx| {
                this.request(Pending::Open(action.path.clone()), window, cx);
            }))
            .on_action(cx.listener(|this, action: &ImportMidiPath, window, cx| {
                this.import_midi_file(action.path.clone(), false, window, cx);
            }))
            .on_action(cx.listener(|this, action: &ConsolidateClips, window, cx| {
                this.consolidate(action.clips.clone(), window, cx);
            }))
            .on_action(cx.listener(|this, action: &ConvertToMidi, window, cx| {
                this.convert_to_midi(action.clip, window, cx);
            }))
            .on_action(cx.listener(|this, action: &ResampleToAudio, window, cx| {
                this.resample(action, window, cx);
            }))
            .on_action(
                cx.listener(|_, action: &menus::FromMenu, window: &mut Window, cx| {
                    window.dispatch_action(action.action(), cx);
                }),
            )
    }
}
